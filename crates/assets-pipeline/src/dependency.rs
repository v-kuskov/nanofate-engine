//! The Dependency Context: how a processor asks the Asset Cooker for an asset
//! that it does not cook itself.

use std::{
    collections::BTreeMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard},
};

use assets::{
    Asset, AssetRef, BlobHash, ImageAsset, ImageAssetPurpose, ModelAsset, RequestIdentity,
};
use thiserror::Error;
use vfs::VfsPath;

use crate::config::{ConfigChain, ConfigChains, ConfigError, Resolution};
use crate::content::{GeometryContent, ImageContent, ROOT_NAME};
use crate::cook::{AssetPathError, mirrored_path};
use crate::processor::{
    ImageProcessor, ImageSettings, ModelProcessor, ModelSettings, Processor, ProcessorEntry,
    ProcessorRegistry, ProcessorSettings,
};

/// Part of a request that names the kind of content that it reads, so a source
/// path and a blob hash cannot name one request.
const SOURCE: &[u8] = b"source";

/// Part of a request that names a blob that a processor decoded.
const BLOB: &[u8] = b"blob";

/// Part of a request that names a Model of content that a processor imported.
const MODEL: &[u8] = b"model";

/// The assets that one processor asked for while it packed one source file.
///
/// The identity of a Subasset follows from its request, so the context computes
/// it when the processor asks and the ref that it returns is the final value.
/// Two requests of one identity give one Subasset, and two requests of another
/// identity give two.
///
/// The map of Subassets belongs to one Asset File, so two files that read equal
/// bytes store one copy each. No cook-wide map holds them. Every context of that
/// file shares the map, including the context of a Subasset, so a request that a
/// Subasset makes lands in the file that holds it.
pub struct DependencyContext {
    chains: Arc<ConfigChains>,
    output_root: VfsPath,
    chain: ConfigChain,
    registry: ProcessorRegistry,
    stack: Vec<VfsPath>,
    requests: Arc<Mutex<BTreeMap<RequestIdentity, Subasset>>>,
}

impl fmt::Debug for DependencyContext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DependencyContext")
            .field("output_root", &self.output_root)
            .field("chain", &self.chain)
            .field("registry", &self.registry)
            .field("subasset_count", &self.request_count())
            .finish_non_exhaustive()
    }
}

/// One asset that a processor asks the Asset Cooker to store.
///
/// A request names a source file or image content that the processor already
/// decoded. No request names a resource inside a source file, because a Content
/// Config names files, so an image that lies inside a glTF can never become a
/// Named Asset of its own.
#[derive(Debug)]
pub enum Request<'a> {
    /// A source file, packed with the settings that its Content Configs give it.
    File(&'a VfsPath),
    /// A source file, packed as a texture for one purpose.
    Texture(&'a VfsPath, ImageAssetPurpose),
    /// A Model cooked from a Node of content that the processor already
    /// imported, under the settings of the Model Processor.
    ///
    /// The content is behind a shared handle, so one import serves every root of
    /// one source and no payload is copied.
    Model {
        /// The content that the Model comes from.
        content: Arc<GeometryContent>,
        /// The settings of the Model Processor, whose root names the Node of the
        /// content that becomes node 0 of the Model.
        settings: ModelSettings,
    },
    /// An image that the processor already decoded.
    Image {
        /// The identity of the blob that the processor decoded, from
        /// [blob_hash]. A blob carries no name, so its bytes are its identity.
        hash: BlobHash,
        /// The name of the image, which only names it in a failure message.
        name: &'a str,
        /// The decoded image.
        content: ImageContent,
        /// The purpose that the renderer reads the image with.
        purpose: ImageAssetPurpose,
    },
}

impl DependencyContext {
    /// Creates the context of one Asset File.
    ///
    /// `stack` holds the sources that the cook is already cooking, the last of
    /// which is the source of this file, so a reference to one of them is a
    /// cycle. `chain` holds the Content Configs that cover the source, and
    /// `chains` holds the chain of every directory of the cook, which the
    /// context resolves a reference against.
    #[must_use]
    pub fn new(
        chains: Arc<ConfigChains>,
        output_root: VfsPath,
        chain: ConfigChain,
        registry: ProcessorRegistry,
        stack: Vec<VfsPath>,
    ) -> Self {
        Self {
            chains,
            output_root,
            chain,
            registry,
            stack,
            requests: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// Returns the source file that the cook packs into this Asset File.
    ///
    /// # Panics
    ///
    /// Panics when the context holds no source, which is a cooker that does
    /// not name the file it cooks.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        self.stack
            .last()
            .expect("a dependency context names the source it packs")
    }

    /// Requests the asset that `request` names.
    ///
    /// A request for a source file resolves against the Content Configs that
    /// cover that file: the chain of its own directory, and not the chain of the
    /// file that asks. A source that cooks an Asset File of its own gives the ref
    /// to the Main Asset of that file, and the cook writes that file on its own.
    /// A source whose Content Configs say `cook = false`, or whose settings the
    /// request changes, cooks no file, so the ref names a Subasset of this file
    /// by the identity of the request, which the cook packs from the bytes of the
    /// source. A request for an image that the processor decoded takes its
    /// settings from the Content Configs that cover the asking file, and the ref
    /// always names a Subasset.
    ///
    /// The request reads no bytes and cooks nothing: it records what the cooker
    /// does after the processor returns.
    ///
    /// # Errors
    ///
    /// Returns a [DependencyError] when the request names a source that the cook
    /// is already cooking, a source that does not lie under the content root, a
    /// source that no Content Config resolves, or a source whose settings do not
    /// resolve, and [DependencyError::Type] when the request resolves another
    /// asset type than `T`.
    ///
    /// # Panics
    ///
    /// Panics when a request for decoded image content asks for another asset
    /// type than [`ImageAsset`], which is the only asset type that decoded image
    /// content becomes.
    pub fn import<T: Asset>(
        &mut self,
        request: Request<'_>,
    ) -> Result<AssetRef<T>, DependencyError> {
        match request {
            Request::File(reference) => {
                let (path, chain, resolution) = self.resolved_source::<T>(reference)?;
                if resolution.cook() {
                    return Ok(AssetRef::main_asset(path));
                }
                let config = resolution.config().clone();
                let settings = resolution.settings().clone();
                let processor = resolution.into_processor();
                let identity = source_identity(reference, &settings);
                Ok(self.request_source(reference, identity, chain, config, processor))
            }
            Request::Texture(reference, purpose) => {
                let (path, chain, resolution) = self.resolved_source::<T>(reference)?;
                let own = match resolution.settings() {
                    ProcessorSettings::Image(settings) => *settings,
                    other => return Err(self.type_error::<T>(reference, other.name())),
                };
                let mut settings = own;
                settings.purpose = purpose;
                if resolution.cook() && settings == own {
                    return Ok(AssetRef::main_asset(path));
                }
                let identity = source_identity(reference, &ProcessorSettings::Image(settings));
                if resolution.cook() && !self.requests().contains_key(&identity) {
                    log::warn!(
                        "{reference} is a named image whose named asset {path} cooks with the purpose {:?}, and this file reads it with the purpose {:?}, so the cooker embeds a copy as a Subasset and the named asset keeps its own purpose",
                        own.purpose,
                        purpose
                    );
                }
                let config = resolution.config().clone();
                Ok(self.request_source(
                    reference,
                    identity,
                    chain,
                    config,
                    Processor::Image(ImageProcessor::new(settings)),
                ))
            }
            Request::Model { content, settings } => {
                if T::TYPE != ModelAsset::TYPE {
                    panic!(
                        "content that a processor imported becomes a model asset, and not the {} that the request asks for",
                        std::any::type_name::<T>()
                    );
                }
                let name = settings
                    .root
                    .clone()
                    .unwrap_or_else(|| ROOT_NAME.to_owned());
                Ok(self.request(
                    model_identity(content.source(), &settings),
                    Subasset::Model {
                        name,
                        content,
                        processor: ModelProcessor::new(settings),
                    },
                ))
            }
            Request::Image {
                hash,
                name,
                content,
                purpose,
            } => {
                if T::TYPE != ImageAsset::TYPE {
                    panic!(
                        "decoded image content becomes an image asset, and not the {} that the request asks for",
                        std::any::type_name::<T>()
                    );
                }
                let mut settings = self.image_settings()?;
                settings.purpose = purpose;
                Ok(self.request(
                    image_identity(hash, &settings),
                    Subasset::Decoded {
                        name: name.to_owned(),
                        processor: ImageProcessor::new(settings),
                        content,
                    },
                ))
            }
        }
    }

    /// Returns the Content Configs that cover `reference`, and the processor and
    /// the Processor Settings that they resolve for it.
    ///
    /// # Errors
    ///
    /// Returns [DependencyError::Cycle] when the cook already cooks the
    /// reference, [DependencyError::Unknown] when no Content Config resolves it,
    /// and [DependencyError::Reference] when its settings do not resolve.
    fn resolve(&self, reference: &VfsPath) -> Result<(ConfigChain, Resolution), DependencyError> {
        if self.stack.contains(reference) {
            return Err(DependencyError::Cycle {
                reference: reference.clone(),
            });
        }

        let chain =
            self.chains
                .chain_of(reference)
                .map_err(|source| DependencyError::Reference {
                    reference: reference.clone(),
                    source: Box::new(source),
                })?;

        match chain.resolve(&self.registry, reference) {
            Ok(Some(resolution)) => Ok((chain, resolution)),
            Ok(None) => Err(DependencyError::Unknown {
                reference: reference.clone(),
            }),
            Err(source) => Err(DependencyError::Reference {
                reference: reference.clone(),
                source: Box::new(source),
            }),
        }
    }

    /// Returns the registry entry of the processor that `resolution` describes.
    ///
    /// # Errors
    ///
    /// Returns [DependencyError::Unsupported] when the registry does not hold the
    /// processor, which is a cooker whose registry and config disagree.
    fn entry(&self, resolution: &Resolution) -> Result<&ProcessorEntry, DependencyError> {
        self.registry
            .get(resolution.settings().name())
            .ok_or(DependencyError::Unsupported)
    }

    /// Returns the Asset File path that mirrors `reference`, the Content Configs
    /// that cover it, and what they resolve for it, once the reference is known
    /// to cook `T`.
    ///
    /// # Errors
    ///
    /// Returns a [DependencyError] as [Self::resolve] does, and
    /// [DependencyError::Type] when the reference cooks another asset type.
    fn resolved_source<T: Asset>(
        &self,
        reference: &VfsPath,
    ) -> Result<(VfsPath, ConfigChain, Resolution), DependencyError> {
        let path = self.mirror(reference)?;
        let (chain, resolution) = self.resolve(reference)?;
        let entry = self.entry(&resolution)?;
        if entry.asset_type() != T::TYPE {
            return Err(self.type_error::<T>(reference, entry.name()));
        }
        Ok((path, chain, resolution))
    }

    /// Returns the error of a request that resolves another asset type than
    /// `T`, or [DependencyError::Unsupported] when no processor of the registry
    /// cooks `T`.
    ///
    /// `reference` is the file that the request names, and `found` is the
    /// processor that resolves for it.
    fn type_error<T: Asset>(&self, reference: &VfsPath, found: &'static str) -> DependencyError {
        match self
            .registry
            .entries()
            .find(|entry| entry.asset_type() == T::TYPE)
        {
            Some(entry) => DependencyError::Type {
                reference: reference.clone(),
                expected: entry.name(),
                found,
            },
            None => DependencyError::Unsupported,
        }
    }

    /// Returns the Asset File path that mirrors `reference`.
    ///
    /// # Errors
    ///
    /// Returns [DependencyError::Mirror] when the path of the reference does not
    /// follow from its content path, which is also how a reference outside the
    /// content root fails.
    fn mirror(&self, reference: &VfsPath) -> Result<VfsPath, DependencyError> {
        mirrored_path(self.chains.content_root(), &self.output_root, reference).map_err(|source| {
            DependencyError::Mirror {
                reference: reference.clone(),
                source,
            }
        })
    }

    /// Takes the next Subasset that the processor requested, with the identity
    /// of the request that produced it, in ascending identity order.
    ///
    /// The map is the one of the whole Asset File, so a request that a Subasset
    /// made at any depth is taken here too. The lock is held for the take only.
    pub(crate) fn next_request(&self) -> Option<(RequestIdentity, Subasset)> {
        self.requests().pop_first()
    }

    /// Returns the number of requests that no part answers yet.
    fn request_count(&self) -> usize {
        self.requests().len()
    }

    /// Returns the map of requests of the Asset File that this context packs.
    ///
    /// # Panics
    ///
    /// Panics when the map is poisoned, which is a task that panicked while it
    /// held the lock.
    fn requests(&self) -> MutexGuard<'_, BTreeMap<RequestIdentity, Subasset>> {
        self.requests
            .lock()
            .expect("no task panics while it holds the request map of an asset file")
    }

    /// Returns the ref of the Subasset that packs `reference` with `processor`
    /// under the identity `identity`, and records the request when the file
    /// holds no Subasset of that identity yet.
    fn request_source<T: Asset>(
        &mut self,
        reference: &VfsPath,
        identity: RequestIdentity,
        chain: ConfigChain,
        config: VfsPath,
        processor: Processor,
    ) -> AssetRef<T> {
        self.request(
            identity,
            Subasset::Source {
                path: reference.clone(),
                config,
                processor,
                chain,
            },
        )
    }

    /// Returns the ref of the Subasset that holds `subasset`, and records the
    /// request when the file holds no Subasset of `identity` yet.
    fn request<T: Asset>(&self, identity: RequestIdentity, subasset: Subasset) -> AssetRef<T> {
        self.requests().entry(identity).or_insert(subasset);
        AssetRef::subasset(identity)
    }

    /// Returns the context that packs one Subasset of this file.
    ///
    /// The context shares the request map of this file, so a request that the
    /// Subasset makes belongs to the file that holds it, and the sources that
    /// the cook is already cooking stay on the stack.
    fn sub(&self) -> Self {
        Self {
            chains: Arc::clone(&self.chains),
            output_root: self.output_root.clone(),
            chain: self.chain.clone(),
            registry: self.registry.clone(),
            stack: self.stack.clone(),
            requests: Arc::clone(&self.requests),
        }
    }

    /// Returns the context that packs `source`, a source that this file embeds.
    ///
    /// `source` joins the sources that the cook is already cooking, so a
    /// reference that leads back to one of them is a cycle. `chain` holds the
    /// Content Configs that cover `source`, so the content of the source takes
    /// its settings from its own configs and not from the ones of the file that
    /// embeds it.
    fn embed(&self, source: &VfsPath, chain: &ConfigChain) -> Self {
        let mut context = self.sub();
        context.stack.push(source.clone());
        context.chain = chain.clone();
        context
    }

    /// Returns the Image Settings that the Content Configs resolve.
    fn image_settings(&self) -> Result<ImageSettings, DependencyError> {
        let settings = self
            .chain
            .settings(&self.registry, ImageSettings::NAME)
            .map_err(|source| DependencyError::Settings {
                source: Box::new(source),
            })?;
        match settings {
            Some(ProcessorSettings::Image(settings)) => Ok(settings),
            _ => panic!("the registry holds the image processor with image settings"),
        }
    }
}

/// One asset that a processor asked the cooker to store as a Subasset.
///
/// A Subasset comes from content that a processor of the asking file already
/// decoded, or from a source file whose bytes the cooker imports into the
/// asking file, because that source cooks no asset file of its own or because
/// the asking file reads it with other settings than the source holds.
pub(crate) enum Subasset {
    /// A Model cooked from content that a processor of the asking file imported.
    Model {
        /// The name of the root of the Model, which only names it in a failure
        /// message.
        name: String,
        /// The content that the Model comes from.
        content: Arc<GeometryContent>,
        /// The processor that cooks the Model, which holds the root it cooks.
        processor: ModelProcessor,
    },
    /// An image that a processor of the asking file decoded.
    Decoded {
        /// The name of the image inside the source file that the processor read.
        name: String,
        /// The processor that packs the image.
        processor: ImageProcessor,
        /// The decoded image.
        content: ImageContent,
    },
    /// A source file that the asking file embeds.
    Source {
        /// The source file.
        path: VfsPath,
        /// The Content Config that selected the processor.
        config: VfsPath,
        /// The processor that packs the content of the source.
        processor: Processor,
        /// The Content Configs that cover the source.
        chain: ConfigChain,
    },
}

impl Subasset {
    /// Returns the Dependency Context that packs this Subasset.
    ///
    /// A source that the asking file embeds joins the sources that the cook is
    /// already cooking, so a reference that leads back to one of them is a
    /// cycle.
    pub(crate) fn context(&self, parent: &DependencyContext) -> DependencyContext {
        match self {
            Self::Model { .. } | Self::Decoded { .. } => parent.sub(),
            Self::Source { path, chain, .. } => parent.embed(path, chain),
        }
    }
}

/// Returns the identity of the request that packs `reference` under `settings`.
///
/// A source file is named by its path, so two requests for one path give one
/// Subasset. The canonical text of the settings is part of the identity, because
/// a processor may read one source with two purposes.
fn source_identity(reference: &VfsPath, settings: &ProcessorSettings) -> RequestIdentity {
    RequestIdentity::of(&[
        SOURCE,
        reference.as_str().as_bytes(),
        settings.canonical().as_bytes(),
    ])
}

/// Returns the identity of the request that cooks the Node that the root of
/// `settings` names out of `source`.
///
/// The root is part of the canonical text of the settings, so two Models of one
/// source are two requests even when they read one subtree: a Model cooked from
/// the root of the content and one cooked from a child of it must stay two
/// entries of the Asset File.
fn model_identity(source: &VfsPath, settings: &ModelSettings) -> RequestIdentity {
    RequestIdentity::of(&[
        MODEL,
        source.as_str().as_bytes(),
        settings.canonical().as_bytes(),
    ])
}

/// Returns the identity of the request for the blob that `hash` names under
/// `settings`.
///
/// A blob carries no name, so the bytes of the blob are its identity: two images
/// that one name of the file covers stay two images, and two images with equal
/// bytes give one.
fn image_identity(hash: BlobHash, settings: &ImageSettings) -> RequestIdentity {
    RequestIdentity::of(&[BLOB, &hash.to_le_bytes(), settings.canonical().as_bytes()])
}

/// A reason a processor did not receive the asset that it requested.
#[derive(Debug, Error)]
pub enum DependencyError {
    /// The reference is a source that the cook is already cooking.
    #[error("the reference {reference} is a source that the cook is already cooking")]
    Cycle {
        /// The reference that the processor asked for.
        reference: VfsPath,
    },
    /// No Content Config resolves the reference as a source of its own.
    #[error("no Content Config resolves the reference {reference} as a source")]
    Unknown {
        /// The reference that the processor asked for.
        reference: VfsPath,
    },
    /// The Content Configs do not resolve the settings of the reference.
    #[error("the settings of the reference {reference} do not resolve: {source}")]
    Reference {
        /// The reference that the processor asked for.
        reference: VfsPath,
        /// The reason the settings do not resolve.
        #[source]
        source: Box<ConfigError>,
    },
    /// The Content Configs do not resolve the settings of the source.
    #[error("the settings of the source do not resolve: {source}")]
    Settings {
        /// The reason the settings do not resolve.
        #[source]
        source: Box<ConfigError>,
    },
    /// No processor of the registry cooks the asset type that the call asks
    /// for.
    #[error("no processor of the registry cooks the asset type that the call asks for")]
    Unsupported,
    /// The reference cooks another asset type than the call asks for.
    #[error("the reference {reference} cooks the {found} asset, not the {expected} asset")]
    Type {
        /// The reference that the processor asked for.
        reference: VfsPath,
        /// The name of the processor that cooks the asset type asked for.
        expected: &'static str,
        /// The name of the processor that the reference resolves to.
        found: &'static str,
    },
    /// The asset path of the reference does not follow from its content path.
    #[error("the asset path of the reference {reference} does not follow: {source}")]
    Mirror {
        /// The reference that the processor asked for.
        reference: VfsPath,
        /// The reason the asset path does not follow.
        #[source]
        source: AssetPathError,
    },
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use assets::{AssetRef, AudioAsset, ImageAsset, ImageAssetPurpose, ModelAsset, blob_hash};
    use image::{DynamicImage, RgbaImage};
    use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

    use super::{DependencyContext, DependencyError, Request};
    use crate::config::{ConfigChain, ConfigChains};
    use crate::content::ImageContent;
    use crate::processor::ProcessorRegistry;

    /// Returns the context of the file `source`, which cooks against the content
    /// root whose config is `config`.
    fn context(config: &str, source: &str) -> DependencyContext {
        let store = Arc::new(MemorySource::new());
        let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
        builder.mount(Mount {
            point: MountPoint::new("/").unwrap(),
            sources: vec![store],
        });
        let vfs = Arc::new(builder.build());
        vfs.save(
            &VfsPath::new("/content/assets.toml").unwrap(),
            config.as_bytes(),
        )
        .unwrap();

        let content = VfsPath::new("/content").unwrap();
        let chain = ConfigChain::load(&vfs, &content, &content).unwrap();
        DependencyContext::new(
            Arc::new(ConfigChains::new(Arc::clone(&vfs), content)),
            VfsPath::new("/assets").unwrap(),
            chain,
            ProcessorRegistry::new(),
            vec![VfsPath::new(source).unwrap()],
        )
    }

    /// A cycle through a source that cooks no file of its own is still a cycle.
    ///
    /// The cooker cannot reach the cycle today, because no importer reads a
    /// source of its own asset type, so the test drives the context itself.
    #[test]
    fn an_embedded_source_joins_the_sources_that_the_cook_is_cooking() {
        let mut context = context(
            r#"
version = 1

[[rule]]
match = "b.gltf"
cook = false
"#,
            "/content/a.gltf",
        );
        let b = VfsPath::new("/content/b.gltf").unwrap();

        let reference = context
            .import::<ModelAsset>(Request::File(&b))
            .expect("the source is embedded");

        let (identity, subasset) = context.next_request().expect("the request is recorded");
        assert_eq!(
            reference.identity(),
            Some(identity),
            "the ref that the processor received is the identity of the recorded request"
        );
        let mut embedded = subasset.context(&context);
        let error = embedded
            .import::<ModelAsset>(Request::File(&b))
            .expect_err("the source reaches itself");

        assert!(matches!(error, DependencyError::Cycle { .. }), "{error:?}");
    }

    /// The asset type of the reference decides whether the import holds, and not
    /// the name of the processor that cooks the asset.
    ///
    /// Two processors cook the audio asset, so a rule that selects the second of
    /// them must still import as an audio asset.
    #[test]
    fn a_reference_imports_as_its_asset_type_and_not_as_its_processor() {
        let mut context = context(
            r#"
version = 1

[[rule]]
match = "*.wav"
processor = "pcm"
cook = false
"#,
            "/content/a.gltf",
        );
        let wav = VfsPath::new("/content/b.wav").unwrap();

        let reference = context
            .import::<AudioAsset>(Request::File(&wav))
            .expect("the source cooks an audio asset");

        assert!(
            reference.identity().is_some(),
            "the source is embedded as a Subasset"
        );
    }

    /// One source read with three purposes gives three Subassets, and one purpose
    /// read twice gives one.
    #[test]
    fn two_purposes_for_one_source_give_two_subassets() {
        let mut context = context(
            r#"
version = 1

[[rule]]
match = "*.png"
cook = false
"#,
            "/content/a.gltf",
        );
        let tex = VfsPath::new("/content/tex.png").unwrap();

        let normal = context
            .import::<ImageAsset>(Request::Texture(&tex, ImageAssetPurpose::Normal))
            .expect("the source is embedded");
        let linear = context
            .import::<ImageAsset>(Request::Texture(&tex, ImageAssetPurpose::NonColor))
            .expect("the source is embedded");
        let color = context
            .import::<ImageAsset>(Request::Texture(&tex, ImageAssetPurpose::Texture))
            .expect("the source is embedded");
        let again = context
            .import::<ImageAsset>(Request::Texture(&tex, ImageAssetPurpose::Normal))
            .expect("the source is embedded");

        assert_ne!(normal, linear, "one purpose is not another");
        assert_ne!(normal, color, "one purpose is not another");
        assert_ne!(linear, color, "one purpose is not another");
        assert_eq!(again, normal, "one purpose gives one Subasset");
    }

    /// A source that already holds the purpose that the caller asks for keeps the
    /// ref to its own file, and a source that cooks no file is embedded.
    #[test]
    fn a_purpose_that_the_source_already_holds_refs_its_own_file() {
        let mut context = context("version = 1", "/content/a.gltf");
        let tex = VfsPath::new("/content/tex.png").unwrap();

        let reference = context
            .import::<ImageAsset>(Request::Texture(&tex, ImageAssetPurpose::Texture))
            .expect("the source cooks an image asset");

        assert_eq!(
            reference,
            AssetRef::main_asset(VfsPath::new("/assets/tex.asset").unwrap())
        );
    }

    /// A source that cooks no file is embedded even when it already holds the
    /// purpose that the caller asks for.
    #[test]
    fn a_source_that_cooks_no_file_is_embedded_with_its_own_purpose() {
        let mut context = context(
            r#"
version = 1

[[rule]]
match = "*.png"
cook = false
"#,
            "/content/a.gltf",
        );
        let tex = VfsPath::new("/content/tex.png").unwrap();

        let texture = context
            .import::<ImageAsset>(Request::Texture(&tex, ImageAssetPurpose::Texture))
            .expect("the source is embedded");
        let image = context
            .import::<ImageAsset>(Request::File(&tex))
            .expect("the source is embedded");

        assert!(
            texture.identity().is_some(),
            "the source is embedded as a Subasset"
        );
        assert_eq!(
            image, texture,
            "one source and one settings give one Subasset"
        );
    }

    /// An image that a processor decoded becomes a Subasset of the asking file,
    /// and one image read twice with one purpose gives one Subasset.
    #[test]
    fn a_decoded_image_becomes_one_subasset_per_purpose() {
        let mut context = context("version = 1", "/content/a.gltf");
        let image = || {
            ImageContent::from(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
                1,
                1,
                image::Rgba([1, 2, 3, 255]),
            )))
        };

        let color = context
            .import::<ImageAsset>(Request::Image {
                hash: blob_hash(b"albedo"),
                name: "albedo",
                content: image(),
                purpose: ImageAssetPurpose::Texture,
            })
            .expect("the image becomes a Subasset");
        let normal = context
            .import::<ImageAsset>(Request::Image {
                hash: blob_hash(b"albedo"),
                name: "albedo",
                content: image(),
                purpose: ImageAssetPurpose::Normal,
            })
            .expect("the image becomes a Subasset");
        let again = context
            .import::<ImageAsset>(Request::Image {
                hash: blob_hash(b"albedo"),
                name: "albedo",
                content: image(),
                purpose: ImageAssetPurpose::Texture,
            })
            .expect("the image becomes a Subasset");

        assert_ne!(color, normal, "one purpose is not another");
        assert_eq!(again, color, "one image and one settings give one Subasset");
    }

    /// Two images of one file stay two Subassets when they carry one name,
    /// because the bytes of the blob are the identity of the image.
    #[test]
    fn two_images_with_one_name_become_two_subassets() {
        let mut context = context("version = 1", "/content/a.gltf");
        let image = |value: u8| {
            ImageContent::from(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
                1,
                1,
                image::Rgba([value, 2, 3, 255]),
            )))
        };

        let first = context
            .import::<ImageAsset>(Request::Image {
                hash: blob_hash(b"first"),
                name: "shared",
                content: image(1),
                purpose: ImageAssetPurpose::Texture,
            })
            .expect("the image becomes a Subasset");
        let second = context
            .import::<ImageAsset>(Request::Image {
                hash: blob_hash(b"second"),
                name: "shared",
                content: image(9),
                purpose: ImageAssetPurpose::Texture,
            })
            .expect("the image becomes a Subasset");

        assert_ne!(first, second, "one name is not one image");
    }

    /// Two blobs with equal bytes give one Subasset, because a blob is named by
    /// its bytes and not by the name that a material gives it.
    #[test]
    fn two_images_with_one_blob_become_one_subasset() {
        let mut context = context("version = 1", "/content/a.gltf");
        let image = || {
            ImageContent::from(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
                1,
                1,
                image::Rgba([1, 2, 3, 255]),
            )))
        };

        let first = context
            .import::<ImageAsset>(Request::Image {
                hash: blob_hash(b"one"),
                name: "one",
                content: image(),
                purpose: ImageAssetPurpose::Texture,
            })
            .expect("the image becomes a Subasset");
        let second = context
            .import::<ImageAsset>(Request::Image {
                hash: blob_hash(b"one"),
                name: "two",
                content: image(),
                purpose: ImageAssetPurpose::Texture,
            })
            .expect("the image becomes a Subasset");

        assert_eq!(second, first, "one blob and one settings give one Subasset");
    }

    /// The identity of a blob is the hash of its bytes, so the bytes of two
    /// images give two identities and never one.
    #[test]
    fn one_blob_has_one_identity() {
        assert_eq!(blob_hash(b"one image"), blob_hash(b"one image"));
        assert_ne!(blob_hash(b"one image"), blob_hash(b"two image"));
    }

    /// A decoded image is an Image Asset, so a processor that asks for another
    /// asset type makes a mistake that the cooker reports at once.
    #[test]
    #[should_panic(expected = "ModelAsset")]
    fn a_decoded_image_imports_only_as_an_image_asset() {
        let mut context = context("version = 1", "/content/a.gltf");
        let content = ImageContent::from(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            1,
            1,
            image::Rgba([1, 2, 3, 255]),
        )));

        let _ = context.import::<ModelAsset>(Request::Image {
            hash: blob_hash(b"albedo"),
            name: "albedo",
            content,
            purpose: ImageAssetPurpose::Texture,
        });
    }
}
