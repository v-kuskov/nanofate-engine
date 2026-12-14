// SPDX-License-Identifier: GPL-3.0-or-later

//! The Dependency Context: how a processor asks the Asset Cooker for an asset
//! that it does not cook itself.

use std::{fmt, marker::PhantomData, sync::Arc};

use assets::{Asset, AssetId, AssetRef, BlobHash};
use vfs::VfsPath;

use crate::AssetProcessingError;
use crate::content::{GeometryContent, ImageContent, Reads};
use crate::cook::{CookMode, CookTask, Describe, HeldTask, Record};
use crate::processor::{
    ImageProcessor, ImageSettings, ModelProcessor, ModelSettings, Processor, ProcessorEntry,
    ProcessorSettings, Settings,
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
/// dependency. The id of a request follows from the request itself, so two
/// requests of one id name one Member, and the set of every Asset Id that the
/// cook has queued is what packs that Member once.
///
/// The context owns the Members that its processor asked for, in the order that
/// it asked for them. Nothing is shared between contexts, so a Task reaches no
/// other Task's list, and the cook takes the asks of a Task out of its own
/// context once the Task has settled.
///
/// The context resolves no processor and no settings, so no script decides the
/// identity of an asset on the processor's behalf: the processor passes the
/// settings in its request.
///
/// Every context names the one Member that it packs, so a context always knows
/// the id that its dependencies hang from and the id that its Bundle Record
/// answers about. The cook anchors a Bundle with the context of its first Root
/// Asset, which names the source of the Bundle and the Bundle Record that every
/// other context of the Bundle reads.
pub struct DependencyContext {
    source: VfsPath,
    member: AssetId,
    asked: Vec<(AssetId, Member)>,
    mode: CookMode,
    record: Option<Arc<Record>>,
    reads: Arc<Reads>,
}

impl fmt::Debug for DependencyContext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DependencyContext")
            .field("source", &self.source)
            .field("member_count", &self.asked.len())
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
    id: AssetId,
    member: Member,
    settings: PhantomData<fn() -> S>,
}

impl<S: Settings> fmt::Debug for Held<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Held")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Held<ModelSettings> {
    /// Records the request for the Model that `settings` cook from `content`,
    /// under the name that `name` gives, packed from the files that `reads`
    /// holds.
    ///
    /// The name is the one that the asking processor gives the Model, so the
    /// Cooker writes it in the name table of the Bundle and the game addresses
    /// the Model by it. It also names the Model in a failure message.
    ///
    /// `reads` is the set of the import that `content` came from, so the cook
    /// packs the Model again when a file that the import read changes.
    #[must_use]
    pub fn model(
        name: &str,
        content: Arc<GeometryContent>,
        settings: ModelSettings,
        reads: Arc<Reads>,
    ) -> Self {
        let id = source_id(content.source(), &settings.clone().into_settings());
        Self {
            id,
            member: Member::Model {
                name: name.to_owned(),
                content,
                processor: ModelProcessor::new(settings),
                reads,
            },
            settings: PhantomData,
        }
    }
}

impl Held<ImageSettings> {
    /// Records the request for the image that `settings` pack from the content
    /// that `hash` names.
    ///
    /// A blob carries no name, so the bytes of the blob are its id, and
    /// `name` only names it in a failure message.
    #[must_use]
    pub fn image(
        hash: BlobHash,
        name: &str,
        content: ImageContent,
        settings: ImageSettings,
    ) -> Self {
        Self {
            id: blob_id(hash, &settings.into_settings()),
            member: Member::Decoded {
                name: name.to_owned(),
                processor: ImageProcessor::new(settings),
                content,
            },
            settings: PhantomData,
        }
    }
}

impl DependencyContext {
    /// Creates the context of the Member of `id`, which the cook packs from
    /// `source`.
    #[must_use]
    pub fn new(source: VfsPath, id: AssetId) -> Self {
        Self::over(source, id)
    }

    /// Returns the context of a Bundle that the cook packs in `mode`.
    ///
    /// The mode decides how the Task stores the payload of the asset that the
    /// processor writes. No processor reads the mode: the Processor Settings
    /// alone choose the format.
    #[must_use]
    pub(crate) fn with_mode(mut self, mode: CookMode) -> Self {
        self.mode = mode;
        self
    }

    /// Returns the source file that the cook packs for this context.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Returns the Cook Mode of the cook that packs this Bundle.
    ///
    /// The Task reads the mode to store the payload that the processor wrote.
    #[must_use]
    pub(crate) fn mode(&self) -> CookMode {
        self.mode
    }

    /// Returns the context of the cook that reads the Bundle Record `record`.
    ///
    /// The record is the one of the Debug Bundle that this context packs, so a
    /// processor that asks whether the cook keeps its Member asks the record of
    /// the Bundle that holds it.
    #[must_use]
    pub(crate) fn with_record(mut self, record: Arc<Record>) -> Self {
        self.record = Some(record);
        self
    }

    /// Returns whether the cook keeps the Member that this context packs, because
    /// the Bundle Record of its Bundle holds it as current.
    ///
    /// A cook that holds no record packs, and so does a Member whose record holds
    /// no row, whose Debug Mode Asset is missing, whose files changed, or whose
    /// Bundle the record does not name.
    ///
    pub(crate) fn keeps(&self) -> bool {
        self.record
            .as_ref()
            .is_some_and(|record| record.current(self.member))
    }

    /// Requests the asset that `request` names.
    ///
    /// The context records the request as the processor gives it and returns the
    /// ref at once, so the ref always names a Member of this Bundle and never
    /// another file. The request reads no bytes and cooks nothing: the Cooker
    /// packs what it names after the processor returns.
    ///
    pub fn import<S: Settings>(
        &mut self,
        request: Request<'_, S>,
    ) -> Result<AssetRef, AssetProcessingError> {
        match request {
            Request::Source { path, settings } => {
                let settings = settings.into_settings();
                let id = source_id(path, &settings);
                let entry = S::entry();
                let processor = entry.construct(settings);
                Ok(self.record::<S::Asset>(
                    id,
                    Member::Source {
                        path: path.clone(),
                        entry,
                        processor,
                    },
                ))
            }
            Request::Content(held) => Ok(self.record::<S::Asset>(held.id, held.member)),
        }
    }

    /// Returns the Members that this context asked for, in the order that it
    /// asked for them, with the Asset Id that each one answers, and leaves the
    /// context without one.
    ///
    /// The cook turns every one of them into a Task of its next wave, so an ask
    /// outlives the context that made it.
    pub(crate) fn take_asked(&mut self) -> Vec<(AssetId, Member)> {
        std::mem::take(&mut self.asked)
    }

    /// Returns the ref of the request of `id`, and records `member` as one that
    /// this context asked for.
    ///
    /// The context answers the ref at once and reads no byte. Whether the id
    /// packs is the cook's decision: the cook queues every Asset Id that it has
    /// not queued yet, so a Member that answers an id the cook already holds
    /// packs nothing.
    fn record<A: Asset>(&mut self, id: AssetId, member: Member) -> AssetRef {
        self.asked.push((id, member));
        if let Some(record) = &self.record {
            record.dependency(self.member, id);
        }
        AssetRef::new::<A>(id)
    }

    /// Returns the context that packs the Member of `id` from `source`, which
    /// reads the Bundle Record of this Bundle and asks for its own Members.
    pub(crate) fn for_member(&self, id: AssetId, source: VfsPath) -> Self {
        Self {
            mode: self.mode,
            record: self.record.clone(),
            ..Self::over(source, id)
        }
    }

    /// Returns the context of the Member of `id`, which the cook packs from
    /// `source`, which has asked for no Member yet.
    ///
    /// The Read Set of a Member holds the source file that it packs, so a Member
    /// whose import reads nothing else is keyed by that file alone.
    fn over(source: VfsPath, id: AssetId) -> Self {
        let reads = Reads::new();
        reads.record(&source);
        Self {
            source,
            member: id,
            asked: Vec::new(),
            mode: CookMode::default(),
            record: None,
            reads: Arc::new(reads),
        }
    }

    /// Returns the files that the import of this Member read.
    ///
    /// The set holds the source file of the Member, so a Member whose import
    /// reads nothing else is keyed by that file alone.
    pub(crate) fn reads(&self) -> Arc<Reads> {
        Arc::clone(&self.reads)
    }
}

/// One request of a processor, as the context records it: the Member that the
/// request packs and what packs it.
pub(crate) enum Member {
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
        /// The files that the import of the content read.
        reads: Arc<Reads>,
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

impl Member {
    /// Returns the Task that cooks this Member of the Bundle that `script`
    /// declares.
    ///
    /// The Task copies every fact that it needs, so the context that asked for
    /// the Member may fall as soon as this call returns. `anchor` names the
    /// source of the Bundle for a Member that carries none, which is the image
    /// that a processor decoded from a source that the Task of the asking Member
    /// read.
    pub(crate) fn task(
        self,
        id: AssetId,
        anchor: &DependencyContext,
        script: &VfsPath,
    ) -> Box<dyn CookTask> {
        match self {
            Self::Source {
                path,
                entry,
                processor,
            } => {
                let describe = Describe {
                    id,
                    source: &path,
                    subject: path.as_str(),
                    processor: entry.name(),
                    name: None,
                };
                processor.task(script, describe)
            }
            Self::Model {
                name,
                content,
                processor,
                reads,
            } => {
                let source = content.source().clone();
                let describe = Describe {
                    id,
                    source: &source,
                    subject: &name,
                    processor: ModelSettings::NAME,
                    name: Some(&name),
                };
                Box::new(HeldTask::new(
                    content,
                    processor,
                    Some(reads),
                    script.clone(),
                    describe,
                ))
            }
            Self::Decoded {
                name,
                processor,
                content,
            } => {
                let source = anchor.source().clone();
                let describe = Describe {
                    id,
                    source: &source,
                    subject: &name,
                    processor: ImageSettings::NAME,
                    name: None,
                };
                Box::new(HeldTask::new(
                    Arc::new(content),
                    processor,
                    None,
                    script.clone(),
                    describe,
                ))
            }
        }
    }
}

/// Returns the id of the request for `path`, which `settings` pack.
///
/// A source file is named by its path, so two requests for one path under one
/// set of settings give one request, and two sets of settings give two.
pub(crate) fn source_id(path: &VfsPath, settings: &ProcessorSettings) -> AssetId {
    AssetId::of(&[
        FILE,
        path.as_str().as_bytes(),
        settings.canonical().as_bytes(),
    ])
}

/// Returns the id of the request for the blob that `hash` names, which
/// `settings` pack.
///
/// A blob carries no name, so the bytes of the blob are its id: two images
/// that one name of the file covers stay two requests, and two images with equal
/// bytes give one.
fn blob_id(hash: BlobHash, settings: &ProcessorSettings) -> AssetId {
    AssetId::of(&[BLOB, &hash.to_le_bytes(), settings.canonical().as_bytes()])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use assets::{AssetId, ImageAssetPurpose, blob_hash};
    use image::{DynamicImage, RgbaImage};
    use vfs::VfsPath;

    use super::{DependencyContext, Held, Request};
    use crate::content::ImageContent;
    use crate::processor::{
        AudioQuality, Bitrate, Channel, ImageSettings, OpusSampleRate, OpusSettings, PcmSampleRate,
        PcmSettings, Settings, SettingsError, ShaderSettings,
    };

    fn image_settings(purpose: ImageAssetPurpose) -> ImageSettings {
        ImageSettings {
            purpose,
            mips: false,
            compression: false,
        }
    }

    fn pcm_settings() -> PcmSettings {
        PcmSettings {
            sample_rate: PcmSampleRate::new(48_000).unwrap(),
            channel: Channel::Source,
        }
    }

    fn opus_settings() -> OpusSettings {
        OpusSettings {
            sample_rate: OpusSampleRate::Hz48000,
            channel: Channel::Source,
            bitrate: Bitrate::Kbit96,
            audio_quality: AudioQuality::Quality6,
        }
    }

    /// Returns the context of the Bundle that packs `source`.
    fn context(source: &str) -> DependencyContext {
        DependencyContext::new(VfsPath::new(source).unwrap(), AssetId::of(&[b"source"]))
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
        let mut context = context("/content/a.gltf");
        let wav = VfsPath::new("/content/b.wav").unwrap();

        let pcm = context
            .import(Request::Source {
                path: &wav,
                settings: pcm_settings(),
            })
            .expect("the source packs");
        let opus = context
            .import(Request::Source {
                path: &wav,
                settings: opus_settings(),
            })
            .expect("the source packs");
        let again = context
            .import(Request::Source {
                path: &wav,
                settings: pcm_settings(),
            })
            .expect("the source packs");

        assert_ne!(
            pcm, opus,
            "one source read by two processors gives two entries"
        );
        assert_eq!(again, pcm, "one processor and one settings give one entry");
    }

    /// A source that a Bundle requests gives one Member of that Bundle, so no
    /// ref names another file.
    #[test]
    fn a_source_that_a_bundle_requests_gives_one_member_of_that_bundle() {
        let mut context = context("/content/a.gltf");
        let tex = VfsPath::new("/content/tex.png").unwrap();
        let settings = image_settings(ImageAssetPurpose::Texture);

        let reference = context
            .import(Request::Source {
                path: &tex,
                settings,
            })
            .expect("the source is embedded");
        let again = context
            .import(Request::Source {
                path: &tex,
                settings,
            })
            .expect("the source is embedded");

        assert_eq!(again, reference, "one request gives one entry of this file");
    }

    /// One source read with three purposes gives three entries, and one purpose
    /// read twice gives one.
    #[test]
    fn two_purposes_for_one_source_give_two_members() {
        let mut context = context("/content/a.gltf");
        let tex = VfsPath::new("/content/tex.png").unwrap();
        let settings = image_settings;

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

    /// An image that a processor decoded becomes a Member of the Bundle that
    /// asks for it, and one image read twice with one purpose gives one entry.
    #[test]
    fn a_decoded_image_becomes_one_member_per_purpose() {
        let mut context = context("/content/a.gltf");
        let settings = image_settings;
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

    /// Two images of one file stay two entries when they carry one name, because
    /// the bytes of the blob are the id of the image.
    #[test]
    fn two_images_with_one_name_become_two_members() {
        let mut context = context("/content/a.gltf");
        let settings = image_settings(ImageAssetPurpose::Texture);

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
    fn two_images_with_one_blob_become_one_member() {
        let mut context = context("/content/a.gltf");
        let settings = image_settings(ImageAssetPurpose::Texture);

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

    /// The id of a blob is the hash of its bytes, so the bytes of two
    /// images give two identities and never one.
    #[test]
    fn one_blob_has_one_id() {
        assert_eq!(blob_hash(b"one image"), blob_hash(b"one image"));
        assert_ne!(blob_hash(b"one image"), blob_hash(b"two image"));
    }

    /// A shader declaration that omits the stage fails when the Processor
    /// Settings are built, naming the stage.
    #[test]
    fn a_shader_declaration_without_a_stage_fails_naming_the_stage() {
        let error = <ShaderSettings as Settings>::entry()
            .settings(BTreeMap::new())
            .expect_err("the stage is required");

        assert!(
            matches!(
                &error,
                SettingsError::MissingField { key } if key.as_str() == "stage"
            ),
            "{error:?}"
        );
    }
}
