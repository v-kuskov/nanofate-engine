//! The Dependency Context: how a processor asks the Asset Builder for an asset
//! that it does not build itself.

use std::collections::{BTreeMap, VecDeque};

use assets::{Asset, AssetRef, ImageAsset, ImageAssetPurpose};
use image::DynamicImage;
use thiserror::Error;
use vfs::VfsPath;

use crate::build::{AssetPathError, mirrored_path};
use crate::config::{ConfigChain, ConfigError};
use crate::processor::{ImageSettings, ProcessorRegistry, ProcessorSettings};

/// The assets that one processor asked for while it packed one source file.
///
/// The context allocates the index of every Subasset when the processor asks
/// for it, so the processor stores an ordinary value and never learns the
/// layout of the file. Two requests for one image with the same settings give
/// one Subasset, and two requests with different settings give two.
pub struct DependencyContext {
    content_root: VfsPath,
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
    /// cycle. `chain` holds the Content Configs that cover the source.
    #[must_use]
    pub fn new(
        content_root: VfsPath,
        output_root: VfsPath,
        chain: ConfigChain,
        registry: ProcessorRegistry,
        stack: Vec<VfsPath>,
    ) -> Self {
        Self {
            content_root,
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

    /// Requests the Main Asset of the Asset File that `reference` becomes.
    ///
    /// `reference` is the virtual path of a source file, which the context
    /// resolves against the Content Configs that cover it. The request reads no
    /// bytes and builds nothing: it returns the ref that the payload stores, and
    /// the build writes that file on its own.
    ///
    /// # Errors
    ///
    /// Returns a [DependencyError] when the reference is a source that the build
    /// is already building, when no Content Config resolves it, when its
    /// settings do not resolve, when it builds another asset type than `T`, or
    /// when it does not lie under the content root.
    pub fn import<T: Asset>(
        &mut self,
        reference: &VfsPath,
    ) -> Result<AssetRef<T>, DependencyError> {
        if self.stack.contains(reference) {
            return Err(DependencyError::Cycle {
                reference: reference.clone(),
            });
        }

        let resolution = match self.chain.resolve(&self.registry, reference) {
            Ok(Some(resolution)) => resolution,
            Ok(None) => {
                return Err(DependencyError::Unknown {
                    reference: reference.clone(),
                });
            }
            Err(source) => {
                return Err(DependencyError::Reference {
                    reference: reference.clone(),
                    source: Box::new(source),
                });
            }
        };

        let expected = self
            .registry
            .entries()
            .find(|entry| entry.asset_type() == T::TYPE)
            .ok_or(DependencyError::Unsupported)?;
        let found = resolution.settings().name();
        if found != expected.name() {
            return Err(DependencyError::Type {
                reference: reference.clone(),
                expected: expected.name(),
                found,
            });
        }

        let path =
            mirrored_path(&self.content_root, &self.output_root, reference).map_err(|source| {
                DependencyError::Mirror {
                    reference: reference.clone(),
                    source,
                }
            })?;
        Ok(AssetRef::main_asset(path))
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

        let key = Key {
            name: name.to_owned(),
            settings: settings.canonical(),
        };
        if let Some(&index) = self.indices.get(&key) {
            return Ok(AssetRef::subasset(index));
        }

        let index = self.indices.len() + 1;
        self.indices.insert(key, index);
        self.requests.push_back(Subasset {
            name: name.to_owned(),
            settings,
            content,
        });
        Ok(AssetRef::subasset(index))
    }

    /// Takes the next Subasset that the processor requested, in index order.
    pub(crate) fn next_request(&mut self) -> Option<Subasset> {
        self.requests.pop_front()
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

/// One image that a processor asked the builder to store as a Subasset.
pub(crate) struct Subasset {
    /// The name of the image inside the source file.
    pub(crate) name: String,
    /// The settings that the Subasset is packed with.
    pub(crate) settings: ImageSettings,
    /// The image content that the processor read.
    pub(crate) content: DynamicImage,
}

/// What one request for a Subasset is deduplicated on.
///
/// The context belongs to one source file, so the source identity is the name of
/// the image inside it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    /// The name of the image inside the source file.
    name: String,
    /// The canonical text of the settings.
    settings: String,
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
