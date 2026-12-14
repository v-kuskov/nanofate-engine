// SPDX-License-Identifier: GPL-3.0-or-later

//! The error taxonomy of a cook: every reason that a cook did not finish, and
//! the report that holds them.

use std::io;

use assets::AssetId;
use assets::file::PackError;
use thiserror::Error;
use vfs::VfsPath;

use crate::{AssetImportError, AssetProcessingError, bundle::ConfigError, script::ScriptError};

use super::path::AssetPathError;

/// A reason a cook did not finish.
#[derive(Debug, Error)]
pub enum CookError {
    /// A Bundle Config does not hold.
    #[error(transparent)]
    Config(Box<ConfigError>),
    /// The Asset Script does not declare the Bundles of the project.
    #[error(transparent)]
    Script(Box<ScriptError>),
    /// A Root Declaration source does not resolve through the VFS and its Mounts.
    #[error("the source {source} of the bundle {config} is not served by the mounts: {error}")]
    UnservedSource {
        /// The source file that the Root Declaration names.
        source: VfsPath,
        /// The file that declares the Bundle.
        config: VfsPath,
        /// The reason the VFS does not serve the source.
        #[source]
        error: io::Error,
    },
    /// The Cook Selection names a Bundle that the plan does not declare.
    #[error("the plan {plan} declares no Bundle named {name}")]
    UnknownBundle {
        /// The Bundle Name that the plan does not declare.
        name: String,
        /// The file that declares the plan.
        plan: VfsPath,
    },
    /// A directory of the config tree does not list.
    #[error("the directory {path} does not list: {source}")]
    List {
        /// The directory.
        path: VfsPath,
        /// The reason the directory does not list.
        #[source]
        source: io::Error,
    },
    /// Two Bundle Configs declare one root name.
    #[error(
        "the configs {first} and {second} both declare the root {name}, and a root name is unique across the project"
    )]
    RootName {
        /// The root name that both configs declare.
        name: String,
        /// The config that the cook walks first.
        first: VfsPath,
        /// The config that the cook walks second.
        second: VfsPath,
    },
    /// One Bundle Config declares two Root Assets of one Asset Id.
    #[error(
        "the config {config} gives the roots {first} and {second} the same Asset Id {id}, and a bundle holds one entry per Asset Id"
    )]
    AssetId {
        /// The config file.
        config: VfsPath,
        /// The Asset Id that both roots give.
        id: AssetId,
        /// The root that the config declares first.
        first: String,
        /// The root that the config declares second.
        second: String,
    },
    /// Two parts of one Bundle carry one name.
    #[error(
        "the bundle {config} holds two parts named {name}, the assets {first} and {second}, and a name reaches one entry"
    )]
    Name {
        /// The config file.
        config: VfsPath,
        /// The name that both parts carry.
        name: String,
        /// One part of that name.
        first: AssetId,
        /// The other part of that name.
        second: AssetId,
    },
    /// A name of a Root Asset or of a Member holds a character that is not
    /// ASCII.
    #[error(
        "the config {config} gives an asset the name {name}, and a Bundle records only ASCII names"
    )]
    NameText {
        /// The config file.
        config: VfsPath,
        /// The name that holds a character that is not ASCII.
        name: assets::AssetName,
    },
    /// A name of a Root Asset or of a Member holds more characters than a Bundle
    /// records.
    ///
    /// The variant exists so that the cook reports the name instead of panicking
    /// on it.
    #[error(
        "the config {config} gives an asset a name of {len} characters, and a Bundle records a name of at most {limit} characters"
    )]
    NameLength {
        /// The config file.
        config: VfsPath,
        /// Characters that the name holds.
        len: usize,
        /// Most characters that a Bundle records for a name.
        limit: usize,
    },
    /// A source does not import.
    #[error("the source {source} of the bundle {config} does not import: {error}")]
    Import {
        /// The source file.
        source: VfsPath,
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The reason the source does not import.
        #[source]
        error: AssetImportError,
    },
    /// A source does not process.
    #[error("the source {source} of the bundle {config} does not process: {error}")]
    Process {
        /// The source file.
        source: VfsPath,
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The reason the source does not process.
        #[source]
        error: AssetProcessingError,
    },
    /// An asset that a processor requested does not process.
    ///
    /// The variant names the processor instead of splitting into one variant
    /// per processor, because an image that a Model asks for and a Model that a
    /// collection asks for fail alike: only the name of the processor differs.
    #[error(
        "the {processor} asset {name} of the source {source} in the bundle {config} does not process: {error}"
    )]
    Request {
        /// The source file that requested the asset.
        source: VfsPath,
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The name of the asset that the processor requested: the name of the
        /// image inside the source file, or the name of the Model.
        name: String,
        /// The name that a Bundle Config selects the processor by.
        processor: &'static str,
        /// The reason the asset does not process.
        #[source]
        error: Box<AssetProcessingError>,
    },
    /// A part of a Bundle does not pack into a payload.
    #[error("the source {source} of the bundle {config} does not pack into a payload: {error}")]
    Pack {
        /// The source file that the part holds.
        source: VfsPath,
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The reason the source does not pack.
        #[source]
        error: PackError,
    },
    /// The Bundle path of a config does not follow from its config path.
    #[error(transparent)]
    AssetPath(#[from] AssetPathError),
    /// A path of the config tree does not hold a virtual path.
    #[error("{path} does not name a virtual path: {source}")]
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
    },
    /// A Bundle file does not write.
    #[error("the bundle {config} does not write the file {path}: {error}")]
    Write {
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The Bundle file.
        path: VfsPath,
        /// The reason the file does not write.
        #[source]
        error: io::Error,
    },
    /// A file of the Output Tree does not remove.
    #[error("the file {path} of the Output Tree does not remove: {error}")]
    Remove {
        /// The file.
        path: VfsPath,
        /// The reason the file does not remove.
        #[source]
        error: io::Error,
    },
}

impl From<ConfigError> for CookError {
    fn from(error: ConfigError) -> Self {
        Self::Config(Box::new(error))
    }
}

/// Every failure of one cook, in the order of the paths that they concern: the
/// bundle file of a bundle that did not cook, or the file of the Output Tree
/// that the sweep did not remove.
#[derive(Debug, Error)]
#[error("{}", self.joined())]
pub struct CookFailuresError {
    /// The failures, ordered by the path that each one concerns.
    failures: Vec<CookError>,
}

impl CookFailuresError {
    /// Returns the report of the one failure that stopped the cook before the
    /// build phase.
    pub(super) fn one(error: CookError) -> Self {
        Self {
            failures: vec![error],
        }
    }

    /// Returns the report of `failures`, or `Ok` when the cook held none.
    ///
    /// The report orders its failures by the path that each one concerns.
    pub(super) fn report(mut failures: Vec<(VfsPath, CookError)>) -> Result<(), Self> {
        failures.sort_by(|left, right| left.0.cmp(&right.0));
        if failures.is_empty() {
            return Ok(());
        }

        Err(Self {
            failures: failures.into_iter().map(|(_, error)| error).collect(),
        })
    }

    /// Returns every failure of the cook, in the order of the paths that they
    /// concern.
    pub fn iter(&self) -> impl Iterator<Item = &CookError> {
        self.failures.iter()
    }

    /// Returns the message of every failure, separated by a semicolon.
    fn joined(&self) -> String {
        self.failures
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    }
}

impl IntoIterator for CookFailuresError {
    type Item = CookError;
    type IntoIter = std::vec::IntoIter<CookError>;

    fn into_iter(self) -> Self::IntoIter {
        self.failures.into_iter()
    }
}
