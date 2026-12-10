//! The Dependency Context: how a processor asks the Asset Cooker for an asset
//! that it does not cook itself.

use std::{
    collections::BTreeMap,
    fmt,
    marker::PhantomData,
    sync::{Arc, Mutex, MutexGuard},
};

use assets::{Asset, AssetRef, BlobHash, RequestIdentity};
use thiserror::Error;
use vfs::VfsPath;

use crate::config::{ConfigChain, ConfigError};
use crate::content::{GeometryContent, ImageContent, ROOT_NAME};
use crate::processor::{
    ImageProcessor, ImageSettings, ModelProcessor, ModelSettings, Processor, ProcessorEntry,
    ProcessorRegistry, ProcessorSettings, Settings, SettingsError,
};

/// Part of a request that names a source file.
const FILE: &[u8] = b"file";

/// Part of a request that names a blob that a processor decoded.
const BLOB: &[u8] = b"blob";

/// The assets that one processor asked for while it packed one source file.
///
/// A processor asks by naming the source file, the processor and the settings,
/// and the context records the request as it stands and returns the Asset Ref at
/// once: it reads no bytes, and it resolves no processor and no settings for a
/// dependency. The identity of a request follows from the request itself, so two
/// requests of one identity give one entry and two requests of another identity
/// give two.
///
/// The map of requests belongs to one Asset File, so two files that read equal
/// bytes store one copy each. No cook-wide map holds them. Every context of that
/// file shares the map, including the context of a request, so a request that an
/// entry makes lands in the file that holds it.
///
/// The context reads the Content Configs of the file that it packs for the Image
/// Settings that it hands to a processor, so the processor passes them back in
/// its request and no config fills them in on its behalf.
pub struct DependencyContext {
    chain: ConfigChain,
    registry: ProcessorRegistry,
    source: VfsPath,
    requests: Arc<Mutex<BTreeMap<RequestIdentity, Subasset>>>,
}

impl fmt::Debug for DependencyContext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DependencyContext")
            .field("source", &self.source)
            .field("chain", &self.chain)
            .field("registry", &self.registry)
            .field("subasset_count", &self.request_count())
            .finish_non_exhaustive()
    }
}

/// One asset that a processor asks the Asset Cooker to store.
///
/// A request names the processor that packs the asset beside the settings that
/// belong to it, so the context resolves neither and records the request as it
/// stands. The settings type names the processor, so a request cannot name one
/// processor with the settings of another.
#[derive(Debug)]
pub enum Request<'a, S: Settings> {
    /// A source file, which the Cooker imports and packs with `settings`.
    Source {
        /// The source file.
        path: &'a VfsPath,
        /// The settings of the processor that packs it.
        settings: S,
    },
    /// Content that the asking processor already holds.
    Content(Held<S>),
}

/// Content that the asking processor holds, recorded as the request that packs
/// it.
///
/// A constructor exists for each kind of content that a processor holds, and
/// each one names the settings that pack that content, so a request cannot pair
/// content with the settings of a processor that does not read it. The content
/// is behind a shared handle, so one import serves every Model that one source
/// gives and no payload is copied.
pub struct Held<S: Settings> {
    identity: RequestIdentity,
    subasset: Subasset,
    settings: PhantomData<fn() -> S>,
}

impl<S: Settings> fmt::Debug for Held<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Held")
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}

impl Held<ModelSettings> {
    /// Records the request for the Model that `settings` cook from `content`.
    ///
    /// The name of the request is the name of the root of the content that the
    /// settings name, which only names it in a failure message.
    #[must_use]
    pub fn model(content: Arc<GeometryContent>, settings: ModelSettings) -> Self {
        let name = settings
            .root
            .clone()
            .unwrap_or_else(|| ROOT_NAME.to_owned());
        let identity = source_identity(content.source(), &settings.clone().into_settings());
        Self {
            identity,
            subasset: Subasset::Model {
                name,
                content,
                processor: ModelProcessor::new(settings),
            },
            settings: PhantomData,
        }
    }
}

impl Held<ImageSettings> {
    /// Records the request for the image that `settings` pack from the content
    /// that `hash` names.
    ///
    /// A blob carries no name, so the bytes of the blob are its identity, and
    /// `name` only names it in a failure message.
    #[must_use]
    pub fn image(
        hash: BlobHash,
        name: &str,
        content: ImageContent,
        settings: ImageSettings,
    ) -> Self {
        Self {
            identity: blob_identity(hash, &settings.into_settings()),
            subasset: Subasset::Decoded {
                name: name.to_owned(),
                processor: ImageProcessor::new(settings),
                content,
            },
            settings: PhantomData,
        }
    }
}

impl DependencyContext {
    /// Creates the context of the Asset File that packs `source`.
    ///
    /// `chain` holds the Content Configs that cover `source`, which the context
    /// reads for the Image Settings that it hands to the processor that asks for
    /// an image.
    #[must_use]
    pub fn new(chain: ConfigChain, registry: ProcessorRegistry, source: VfsPath) -> Self {
        Self {
            chain,
            registry,
            source,
            requests: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// Returns the source file that the cook packs into this Asset File.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Requests the asset that `request` names.
    ///
    /// The context records the request as the processor gives it and returns the
    /// ref at once, so the ref always names an entry of this Asset File and never
    /// another file. The request reads no bytes and cooks nothing: the Cooker
    /// packs what it names after the processor returns.
    ///
    /// # Errors
    ///
    /// Returns [DependencyError::Processor] when the settings of the request do
    /// not build the processor that owns them.
    pub fn import<S: Settings>(
        &mut self,
        request: Request<'_, S>,
    ) -> Result<AssetRef<S::Asset>, DependencyError> {
        match request {
            Request::Source { path, settings } => {
                let settings = settings.into_settings();
                let identity = source_identity(path, &settings);
                let entry = S::entry();
                let processor = entry
                    .construct(settings)
                    .map_err(|source| DependencyError::Processor { source })?;
                Ok(self.record(
                    identity,
                    Subasset::Source {
                        path: path.clone(),
                        entry,
                        processor,
                    },
                ))
            }
            Request::Content(held) => Ok(self.record(held.identity, held.subasset)),
        }
    }

    /// Returns the Image Settings that the Content Configs of the file that this
    /// context packs resolve.
    ///
    /// The context hands them to the processor that asks for an image, so the
    /// processor passes them back in its request rather than the context filling
    /// them in.
    ///
    /// # Errors
    ///
    /// Returns [DependencyError::ImageSettings] when the Content Configs of the
    /// asking file do not resolve them.
    ///
    /// # Panics
    ///
    /// Panics when the registry holds the image processor with another kind of
    /// settings, which is a registry that disagrees with itself.
    pub fn image_settings(&self) -> Result<ImageSettings, DependencyError> {
        let settings = self
            .chain
            .settings(&self.registry, ImageSettings::NAME)
            .map_err(|source| DependencyError::ImageSettings {
                source: Box::new(source),
            })?;
        match settings {
            Some(ProcessorSettings::Image(settings)) => Ok(settings),
            _ => panic!("the registry holds the image processor with image settings"),
        }
    }

    /// Takes the next request that the processor made, with the identity of the
    /// request that produced it, in ascending identity order.
    ///
    /// The map is the one of the whole Asset File, so a request that an entry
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

    /// Returns the ref of the request of `identity`, and records `subasset` when
    /// the file holds no request of that identity yet.
    fn record<A: Asset>(&self, identity: RequestIdentity, subasset: Subasset) -> AssetRef<A> {
        self.requests().entry(identity).or_insert(subasset);
        AssetRef::subasset(identity)
    }

    /// Returns the context that packs one request of this file.
    ///
    /// The context shares the request map of this file, so a request that the
    /// entry makes belongs to the file that holds it, and it reads the Content
    /// Configs of the file that this one packs, so the Image Settings of a
    /// request come from the file that asked and not from the file that it
    /// names.
    fn sub(&self) -> Self {
        Self {
            chain: self.chain.clone(),
            registry: self.registry.clone(),
            source: self.source.clone(),
            requests: Arc::clone(&self.requests),
        }
    }
}

/// One asset that a processor asked the cooker to store, as the context records
/// it.
pub(crate) enum Subasset {
    /// A source file that the asking file packs.
    Source {
        /// The source file.
        path: VfsPath,
        /// The entry of the processor that packs it.
        entry: ProcessorEntry,
        /// The processor that packs it.
        processor: Processor,
    },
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
}

impl Subasset {
    /// Returns the Dependency Context that packs this request.
    ///
    /// A request for a source file names that source, so a failure of it names
    /// the source that it reads and not the file that asked.
    pub(crate) fn context(&self, parent: &DependencyContext) -> DependencyContext {
        let mut context = parent.sub();
        if let Self::Source { path, .. } = self {
            context.source = path.clone();
        }
        context
    }
}

/// Returns the identity of the request for `path`, which `settings` pack.
///
/// A source file is named by its path, so two requests for one path under one
/// set of settings give one request, and two sets of settings give two.
fn source_identity(path: &VfsPath, settings: &ProcessorSettings) -> RequestIdentity {
    RequestIdentity::of(&[
        FILE,
        path.as_str().as_bytes(),
        settings.canonical().as_bytes(),
    ])
}

/// Returns the identity of the request for the blob that `hash` names, which
/// `settings` pack.
///
/// A blob carries no name, so the bytes of the blob are its identity: two images
/// that one name of the file covers stay two requests, and two images with equal
/// bytes give one.
fn blob_identity(hash: BlobHash, settings: &ProcessorSettings) -> RequestIdentity {
    RequestIdentity::of(&[BLOB, &hash.to_le_bytes(), settings.canonical().as_bytes()])
}

/// A reason a processor did not receive the asset that it requested.
#[derive(Debug, Error)]
pub enum DependencyError {
    /// The Content Configs of the asking file do not resolve its Image Settings.
    #[error("the Content Configs of the asking file do not resolve its Image Settings: {source}")]
    ImageSettings {
        /// The reason the settings do not resolve.
        #[source]
        source: Box<ConfigError>,
    },
    /// The settings of the request do not build the processor that owns them.
    #[error("the settings of the request do not build the processor that owns them: {source}")]
    Processor {
        /// The reason the settings do not build the processor.
        #[source]
        source: SettingsError,
    },
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use assets::{ImageAssetPurpose, blob_hash};
    use image::{DynamicImage, RgbaImage};
    use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

    use super::{DependencyContext, DependencyError, Held, Request};
    use crate::config::ConfigChain;
    use crate::content::ImageContent;
    use crate::processor::{
        ImageSettings, OpusSettings, PcmSettings, ProcessorRegistry, SettingsError, ShaderSettings,
    };

    /// Returns the context of the file `source`, which packs against the Content
    /// Configs that cover the content root whose config is `config`.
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
            chain,
            ProcessorRegistry::new(),
            VfsPath::new(source).unwrap(),
        )
    }

    /// Returns one decoded image, so a test names the content of a request.
    fn image(value: u8) -> ImageContent {
        ImageContent::from(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            1,
            1,
            image::Rgba([value, 2, 3, 255]),
        )))
    }

    /// A request names the source file, the processor and the settings, so one
    /// source read by two processors gives two entries and one processor read
    /// twice gives one.
    #[test]
    fn a_request_names_the_processor_and_the_settings_of_the_source() {
        let mut context = context("version = 1", "/content/a.gltf");
        let wav = VfsPath::new("/content/b.wav").unwrap();

        let pcm = context
            .import(Request::Source {
                path: &wav,
                settings: PcmSettings::default(),
            })
            .expect("the source packs");
        let opus = context
            .import(Request::Source {
                path: &wav,
                settings: OpusSettings::default(),
            })
            .expect("the source packs");
        let again = context
            .import(Request::Source {
                path: &wav,
                settings: PcmSettings::default(),
            })
            .expect("the source packs");

        assert_ne!(
            pcm, opus,
            "one source read by two processors gives two entries"
        );
        assert_eq!(again, pcm, "one processor and one settings give one entry");
    }

    /// A source that cooks an Asset File of its own is embedded in the file that
    /// asks for it all the same, so no ref names another file.
    #[test]
    fn a_source_that_cooks_a_file_is_embedded_in_the_file_that_asks() {
        let mut context = context("version = 1", "/content/a.gltf");
        let tex = VfsPath::new("/content/tex.png").unwrap();

        let reference = context
            .import(Request::Source {
                path: &tex,
                settings: ImageSettings::default(),
            })
            .expect("the source is embedded");

        assert!(
            reference.identity().is_some(),
            "the source is embedded as an entry of this file"
        );
    }

    /// One source read with three purposes gives three entries, and one purpose
    /// read twice gives one.
    #[test]
    fn two_purposes_for_one_source_give_two_subassets() {
        let mut context = context("version = 1", "/content/a.gltf");
        let tex = VfsPath::new("/content/tex.png").unwrap();
        let settings = |purpose| ImageSettings {
            purpose,
            ..ImageSettings::default()
        };

        let normal = context
            .import(Request::Source {
                path: &tex,
                settings: settings(ImageAssetPurpose::Normal),
            })
            .expect("the source is embedded");
        let linear = context
            .import(Request::Source {
                path: &tex,
                settings: settings(ImageAssetPurpose::NonColor),
            })
            .expect("the source is embedded");
        let color = context
            .import(Request::Source {
                path: &tex,
                settings: settings(ImageAssetPurpose::Texture),
            })
            .expect("the source is embedded");
        let again = context
            .import(Request::Source {
                path: &tex,
                settings: settings(ImageAssetPurpose::Normal),
            })
            .expect("the source is embedded");

        assert_ne!(normal, linear, "one purpose is not another");
        assert_ne!(normal, color, "one purpose is not another");
        assert_ne!(linear, color, "one purpose is not another");
        assert_eq!(again, normal, "one purpose gives one entry");
    }

    /// An image that a processor decoded becomes an entry of the asking file,
    /// and one image read twice with one purpose gives one entry.
    #[test]
    fn a_decoded_image_becomes_one_subasset_per_purpose() {
        let mut context = context("version = 1", "/content/a.gltf");
        let settings = |purpose| ImageSettings {
            purpose,
            ..ImageSettings::default()
        };
        let held =
            |purpose| Held::image(blob_hash(b"albedo"), "albedo", image(1), settings(purpose));

        let color = context
            .import(Request::Content(held(ImageAssetPurpose::Texture)))
            .expect("the image becomes an entry");
        let normal = context
            .import(Request::Content(held(ImageAssetPurpose::Normal)))
            .expect("the image becomes an entry");
        let again = context
            .import(Request::Content(held(ImageAssetPurpose::Texture)))
            .expect("the image becomes an entry");

        assert_ne!(color, normal, "one purpose is not another");
        assert_eq!(again, color, "one image and one settings give one entry");
    }

    /// The context hands the Image Settings of the file that it packs to the
    /// processor, and the processor passes them back, so the Content Config of
    /// the asking file decides the settings of an image that the processor
    /// decoded.
    #[test]
    fn the_image_settings_of_the_asking_file_reach_the_request() {
        let mut plain = context("version = 1", "/content/a.gltf");
        let mut mips = context(
            "version = 1\n\n[default.image]\nmips = true\n",
            "/content/a.gltf",
        );
        let plain_settings = plain
            .image_settings()
            .expect("the config resolves the image settings");
        let mips_settings = mips
            .image_settings()
            .expect("the config resolves the image settings");
        assert!(!plain_settings.mips, "no config builds the Mip Levels");
        assert!(
            mips_settings.mips,
            "the config of the asking file builds the Mip Levels"
        );

        let held = |settings| Held::image(blob_hash(b"albedo"), "albedo", image(1), settings);
        let first = plain
            .import(Request::Content(held(plain_settings)))
            .expect("the image becomes an entry");
        let again = plain
            .import(Request::Content(held(plain_settings)))
            .expect("the image becomes an entry");
        let other = mips
            .import(Request::Content(held(mips_settings)))
            .expect("the image becomes an entry");

        assert_eq!(first, again, "one image and one settings give one entry");
        assert_ne!(
            first, other,
            "the Image Settings of the asking file change the request"
        );
    }

    /// Two images of one file stay two entries when they carry one name, because
    /// the bytes of the blob are the identity of the image.
    #[test]
    fn two_images_with_one_name_become_two_subassets() {
        let mut context = context("version = 1", "/content/a.gltf");
        let settings = ImageSettings::default();

        let first = context
            .import(Request::Content(Held::image(
                blob_hash(b"first"),
                "shared",
                image(1),
                settings,
            )))
            .expect("the image becomes an entry");
        let second = context
            .import(Request::Content(Held::image(
                blob_hash(b"second"),
                "shared",
                image(9),
                settings,
            )))
            .expect("the image becomes an entry");

        assert_ne!(first, second, "one name is not one image");
    }

    /// Two blobs with equal bytes give one entry, because a blob is named by its
    /// bytes and not by the name that a material gives it.
    #[test]
    fn two_images_with_one_blob_become_one_subasset() {
        let mut context = context("version = 1", "/content/a.gltf");
        let settings = ImageSettings::default();

        let first = context
            .import(Request::Content(Held::image(
                blob_hash(b"one"),
                "one",
                image(1),
                settings,
            )))
            .expect("the image becomes an entry");
        let second = context
            .import(Request::Content(Held::image(
                blob_hash(b"one"),
                "two",
                image(1),
                settings,
            )))
            .expect("the image becomes an entry");

        assert_eq!(second, first, "one blob and one settings give one entry");
    }

    /// The identity of a blob is the hash of its bytes, so the bytes of two
    /// images give two identities and never one.
    #[test]
    fn one_blob_has_one_identity() {
        assert_eq!(blob_hash(b"one image"), blob_hash(b"one image"));
        assert_ne!(blob_hash(b"one image"), blob_hash(b"two image"));
    }

    /// A request names the processor through its settings, so the settings must
    /// build the processor before the Cooker packs anything.
    #[test]
    fn a_request_whose_settings_do_not_build_a_processor_fails() {
        let mut context = context("version = 1", "/content/a.gltf");
        let slang = VfsPath::new("/content/a.slang").unwrap();

        let error = context
            .import(Request::Source {
                path: &slang,
                settings: ShaderSettings::default(),
            })
            .expect_err("the stage is required");

        assert!(
            matches!(
                error,
                DependencyError::Processor {
                    source: SettingsError::MissingField { key: "stage" }
                }
            ),
            "{error:?}"
        );
    }
}
