//! The Dependency Context: how a processor asks the Asset Builder for an asset
//! that it does not build itself.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use assets::{Asset, AssetRef, ImageAsset, ImageAssetPurpose};
use image::DynamicImage;
use thiserror::Error;
use vfs::VfsPath;

use crate::build::{AssetPathError, mirrored_path};
use crate::config::{ConfigChain, ConfigChains, ConfigError, Resolution};
use crate::processor::{
    ImageProcessor, ImageSettings, Processor, ProcessorEntry, ProcessorRegistry, ProcessorSettings,
};

/// The assets that one processor asked for while it packed one source file.
///
/// The context allocates the index of every Subasset when the processor asks
/// for it, so the processor stores an ordinary value and never learns the
/// layout of the file. Two requests for one image with the same settings give
/// one Subasset, and two requests with different settings give two.
pub struct DependencyContext {
    chains: Arc<ConfigChains>,
    output_root: VfsPath,
    chain: ConfigChain,
    registry: ProcessorRegistry,
    stack: Vec<VfsPath>,
    indices: BTreeMap<Key, usize>,
    requests: VecDeque<Subasset>,
}

impl DependencyContext {
    /// Creates the context of one Asset File.
    ///
    /// `stack` holds the sources that the build is already building, the last of
    /// which is the source of this file, so a reference to one of them is a
    /// cycle. `chain` holds the Content Configs that cover the source, and
    /// `chains` holds the chain of every directory of the build, which the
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
            indices: BTreeMap::new(),
            requests: VecDeque::new(),
        }
    }

    /// Returns the source file that the build packs into this Asset File.
    ///
    /// # Panics
    ///
    /// Panics when the context holds no source, which is a builder that does
    /// not name the file it builds.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        self.stack
            .last()
            .expect("a dependency context names the source it packs")
    }

    /// Requests the asset that `reference` becomes.
    ///
    /// `reference` is the virtual path of a source file, which the context
    /// resolves against the Content Configs that cover that file: the chain of
    /// its own directory, and not the chain of the file that asks. A source
    /// that builds an asset file of its own gives the ref to the Main Asset of
    /// that file, and the build writes that file on its own. A source whose
    /// Content Configs say `build = false` builds no file, so the ref is the
    /// local index of a Subasset of this file, which the build packs from the
    /// bytes of the source. The request reads no bytes and builds nothing: it
    /// records what the builder does after the processor returns.
    ///
    /// # Errors
    ///
    /// Returns a [DependencyError] when the reference is a source that the build
    /// is already building, when it does not lie under the content root, when no
    /// Content Config resolves it, when its settings do not resolve, or when it
    /// builds another asset type than `T`.
    pub fn import<T: Asset>(
        &mut self,
        reference: &VfsPath,
    ) -> Result<AssetRef<T>, DependencyError> {
        let path = self.mirror(reference)?;
        let (chain, resolution) = self.resolve(reference)?;
        let entry = self.entry(&resolution)?;

        if entry.asset_type() != T::TYPE {
            let expected = self
                .registry
                .entries()
                .find(|entry| entry.asset_type() == T::TYPE)
                .ok_or(DependencyError::Unsupported)?;
            return Err(DependencyError::Type {
                reference: reference.clone(),
                expected: expected.name(),
                found: entry.name(),
            });
        }

        if !resolution.build() {
            let config = resolution.config().clone();
            let settings = canonical_settings(resolution.settings());
            return Ok(self.request(
                Key::Source {
                    path: reference.clone(),
                    settings,
                },
                Subasset::Source {
                    path: reference.clone(),
                    config,
                    processor: resolution.into_processor(),
                    chain,
                },
            ));
        }

        Ok(AssetRef::main_asset(path))
    }

    /// Requests the Image Asset that `reference` becomes with `purpose`.
    ///
    /// `purpose` is the Image Asset Purpose that the asking processor reads the
    /// image with, which is the slot of the material that names the image and not
    /// the setting that the Content Configs hold. Every other setting comes from
    /// the Content Configs that cover `reference`.
    ///
    /// When the source already holds `purpose` and builds an Asset File of its
    /// own, the ref is the Main Asset of that file. Otherwise the ref is the local
    /// index of a Subasset that this file packs from the bytes of the source, so a
    /// source that builds its own Image Asset also carries the copy that the
    /// asking file reads differently. Two purposes for one source give two
    /// Subassets, and one purpose twice gives one.
    ///
    /// # Errors
    ///
    /// Returns a [DependencyError] as [Self::import] does, and
    /// [DependencyError::Type] when the source builds another asset type than an
    /// Image Asset.
    pub fn import_texture(
        &mut self,
        reference: &VfsPath,
        purpose: ImageAssetPurpose,
    ) -> Result<AssetRef<ImageAsset>, DependencyError> {
        let path = self.mirror(reference)?;
        let (chain, resolution) = self.resolve(reference)?;
        let own = match resolution.settings() {
            ProcessorSettings::Image(settings) => *settings,
            other => {
                return Err(DependencyError::Type {
                    reference: reference.clone(),
                    expected: ImageSettings::NAME,
                    found: other.name(),
                });
            }
        };
        let mut settings = own;
        settings.purpose = purpose;

        if resolution.build() && settings == own {
            return Ok(AssetRef::main_asset(path));
        }

        let config = resolution.config().clone();
        Ok(self.request(
            Key::Source {
                path: reference.clone(),
                settings: canonical_settings(&ProcessorSettings::Image(settings)),
            },
            Subasset::Source {
                path: reference.clone(),
                config,
                processor: Processor::Image(ImageProcessor::new(settings)),
                chain,
            },
        ))
    }

    /// Requests a Subasset that holds the Image Asset of `content`.
    ///
    /// `name` is the name of the image inside the source file that the
    /// processor read `content` from, and `purpose` is the way the processor
    /// wants the renderer to read it. Every other setting comes from the Content
    /// Configs that cover the source.
    ///
    /// # Errors
    ///
    /// Returns a [DependencyError] when the Content Configs do not resolve the
    /// settings of the image processor.
    pub fn import_image(
        &mut self,
        name: &str,
        content: DynamicImage,
        purpose: ImageAssetPurpose,
    ) -> Result<AssetRef<ImageAsset>, DependencyError> {
        let mut settings = self.image_settings()?;
        settings.purpose = purpose;

        Ok(self.request(
            Key::Image {
                name: name.to_owned(),
                settings: settings.canonical(),
            },
            Subasset::Decoded {
                name: name.to_owned(),
                processor: ImageProcessor::new(settings),
                content,
            },
        ))
    }

    /// Returns the Content Configs that cover `reference`, and the processor and
    /// the Processor Settings that they resolve for it.
    ///
    /// # Errors
    ///
    /// Returns [DependencyError::Cycle] when the build already builds the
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
    /// processor, which is a builder whose registry and config disagree.
    fn entry(&self, resolution: &Resolution) -> Result<&ProcessorEntry, DependencyError> {
        self.registry
            .get(resolution.settings().name())
            .ok_or(DependencyError::Unsupported)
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

    /// Takes the next Subasset that the processor requested, in index order.
    pub(crate) fn next_request(&mut self) -> Option<Subasset> {
        self.requests.pop_front()
    }

    /// Returns the ref of the Subasset that holds `subasset`, and records the
    /// request when the file holds no Subasset for `key` yet.
    fn request<T: Asset>(&mut self, key: Key, subasset: Subasset) -> AssetRef<T> {
        if let Some(&index) = self.indices.get(&key) {
            return AssetRef::subasset(index);
        }

        let index = self.indices.len() + 1;
        self.indices.insert(key, index);
        self.requests.push_back(subasset);
        AssetRef::subasset(index)
    }

    /// Returns the context that packs one Subasset of this file.
    ///
    /// The context starts with no request of its own, and the sources that the
    /// build is already building stay on the stack.
    fn sub(&self) -> Self {
        Self {
            chains: Arc::clone(&self.chains),
            output_root: self.output_root.clone(),
            chain: self.chain.clone(),
            registry: self.registry.clone(),
            stack: self.stack.clone(),
            indices: BTreeMap::new(),
            requests: VecDeque::new(),
        }
    }

    /// Returns the context that packs `source`, a source that this file embeds.
    ///
    /// `source` joins the sources that the build is already building, so a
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

/// One asset that a processor asked the builder to store as a Subasset.
///
/// A Subasset comes from content that a processor of the asking file already
/// decoded, or from a source file whose bytes the builder imports into the
/// asking file, because that source builds no asset file of its own or because
/// the asking file reads it with other settings than the source holds.
pub(crate) enum Subasset {
    /// An image that a processor of the asking file decoded.
    Decoded {
        /// The name of the image inside the source file that the processor read.
        name: String,
        /// The processor that packs the image.
        processor: ImageProcessor,
        /// The decoded image.
        content: DynamicImage,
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
    /// A source that the asking file embeds joins the sources that the build is
    /// already building, so a reference that leads back to one of them is a
    /// cycle.
    pub(crate) fn context(&self, parent: &DependencyContext) -> DependencyContext {
        match self {
            Self::Decoded { .. } => parent.sub(),
            Self::Source { path, chain, .. } => parent.embed(path, chain),
        }
    }
}

/// What one request for a Subasset is deduplicated on.
///
/// The context belongs to one source file, so the identity of a decoded image is
/// the name of the image inside that file. The identity of a source that the
/// file embeds is its path together with the canonical text of the settings that
/// the Subasset is packed with, because a processor may read one source with two
/// purposes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    /// An image that a processor of the file decoded.
    Image {
        /// The name of the image inside the source file.
        name: String,
        /// The canonical text of the settings.
        settings: String,
    },
    /// A source file that the file embeds.
    Source {
        /// The source file.
        path: VfsPath,
        /// The canonical text of the settings that the Subasset is packed with.
        settings: String,
    },
}

/// Returns the text that a request for a source is deduplicated on.
///
/// A source takes its settings from the Content Configs that cover it, so its
/// path alone tells them apart, and the purpose of an image is the one setting
/// that a processor may override. The text of the image settings therefore joins
/// the path, and no other processor needs a text of its own.
fn canonical_settings(settings: &ProcessorSettings) -> String {
    match settings {
        ProcessorSettings::Image(settings) => settings.canonical(),
        settings => settings.name().to_owned(),
    }
}

/// A reason a processor did not receive the asset that it requested.
#[derive(Debug, Error)]
pub enum DependencyError {
    /// The reference is a source that the build is already building.
    #[error("the reference {reference} is a source that the build is already building")]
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
    /// No processor of the registry builds the asset type that the call asks
    /// for.
    #[error("no processor of the registry builds the asset type that the call asks for")]
    Unsupported,
    /// The reference builds another asset type than the call asks for.
    #[error("the reference {reference} builds the {found} asset, not the {expected} asset")]
    Type {
        /// The reference that the processor asked for.
        reference: VfsPath,
        /// The name of the processor that builds the asset type asked for.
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

    use assets::{AssetRef, AudioAsset, GeometryAsset, ImageAsset, ImageAssetPurpose};
    use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

    use super::{DependencyContext, DependencyError};
    use crate::config::{ConfigChain, ConfigChains};
    use crate::processor::ProcessorRegistry;

    /// Returns the context of the file `source`, which builds against the content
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

    /// A cycle through a source that builds no file of its own is still a cycle.
    ///
    /// The builder cannot reach the cycle today, because no importer reads a
    /// source of its own asset type, so the test drives the context itself.
    #[test]
    fn an_embedded_source_joins_the_sources_that_the_build_is_building() {
        let mut context = context(
            r#"
version = 1

[[rule]]
match = "b.gltf"
build = false
"#,
            "/content/a.gltf",
        );
        let b = VfsPath::new("/content/b.gltf").unwrap();

        let reference = context
            .import::<GeometryAsset>(&b)
            .expect("the source is embedded");
        assert_eq!(reference, AssetRef::subasset(1));

        let subasset = context.next_request().expect("the request is recorded");
        let mut embedded = subasset.context(&context);
        let error = embedded
            .import::<GeometryAsset>(&b)
            .expect_err("the source reaches itself");

        assert!(matches!(error, DependencyError::Cycle { .. }), "{error:?}");
    }

    /// The asset type of the reference decides whether the import holds, and not
    /// the name of the processor that builds the asset.
    ///
    /// Two processors build the audio asset, so a rule that selects the second of
    /// them must still import as an audio asset.
    #[test]
    fn a_reference_imports_as_its_asset_type_and_not_as_its_processor() {
        let mut context = context(
            r#"
version = 1

[[rule]]
match = "*.wav"
processor = "pcm"
build = false
"#,
            "/content/a.gltf",
        );
        let wav = VfsPath::new("/content/b.wav").unwrap();

        let reference = context
            .import::<AudioAsset>(&wav)
            .expect("the source builds an audio asset");

        assert_eq!(reference, AssetRef::subasset(1));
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
build = false
"#,
            "/content/a.gltf",
        );
        let tex = VfsPath::new("/content/tex.png").unwrap();

        let normal = context
            .import_texture(&tex, ImageAssetPurpose::Normal)
            .expect("the source is embedded");
        let linear = context
            .import_texture(&tex, ImageAssetPurpose::NonColor)
            .expect("the source is embedded");
        let color = context
            .import_texture(&tex, ImageAssetPurpose::Texture)
            .expect("the source is embedded");
        let again = context
            .import_texture(&tex, ImageAssetPurpose::Normal)
            .expect("the source is embedded");

        assert_eq!(normal, AssetRef::subasset(1));
        assert_eq!(linear, AssetRef::subasset(2));
        assert_eq!(color, AssetRef::subasset(3));
        assert_eq!(
            again,
            AssetRef::subasset(1),
            "one purpose gives one Subasset"
        );
    }

    /// A source that already holds the purpose that the caller asks for keeps the
    /// ref to its own file, and a source that builds no file is embedded.
    #[test]
    fn a_purpose_that_the_source_already_holds_refs_its_own_file() {
        let mut context = context("version = 1", "/content/a.gltf");
        let tex = VfsPath::new("/content/tex.png").unwrap();

        let reference = context
            .import_texture(&tex, ImageAssetPurpose::Texture)
            .expect("the source builds an image asset");

        assert_eq!(
            reference,
            AssetRef::main_asset(VfsPath::new("/assets/tex.asset").unwrap())
        );
    }

    /// A source that builds no file is embedded even when it already holds the
    /// purpose that the caller asks for.
    #[test]
    fn a_source_that_builds_no_file_is_embedded_with_its_own_purpose() {
        let mut context = context(
            r#"
version = 1

[[rule]]
match = "*.png"
build = false
"#,
            "/content/a.gltf",
        );
        let tex = VfsPath::new("/content/tex.png").unwrap();

        let texture = context
            .import_texture(&tex, ImageAssetPurpose::Texture)
            .expect("the source is embedded");
        let image = context
            .import::<ImageAsset>(&tex)
            .expect("the source is embedded");

        assert_eq!(texture, AssetRef::subasset(1));
        assert_eq!(
            image, texture,
            "one source and one settings give one Subasset"
        );
    }
}
