// SPDX-License-Identifier: GPL-3.0-or-later

//! The reasons that a command of the tool does not do what it was asked.

use std::{io, path::PathBuf};

use assets::{AssetId, AssetName, BundleError};
use assets_pipeline::cook::{AssetPathError, CookError};
use assets_pipeline::script::ScriptError;
use thiserror::Error;
use vfs::VfsPath;

use crate::project::Artifact;

/// A reason the program did not do what it was asked.
#[derive(Debug, Error)]
pub enum ToolError {
    /// The project root does not open as a directory.
    #[error("the project {root} does not open: {source}")]
    Project {
        /// The project root that the command line names.
        root: PathBuf,
        /// The reason the root does not open.
        #[source]
        source: io::Error,
    },
    /// The virtual file system does not hold its own directories.
    #[error("the virtual file system does not hold: {0}")]
    Home(#[source] io::Error),
    /// A virtual path does not hold.
    #[error(transparent)]
    Path(#[from] vfs::PathError),
    /// A directory of the project does not list.
    #[error("the directory {path} does not list: {source}")]
    List {
        /// The directory that does not list.
        path: VfsPath,
        /// The reason the directory does not list.
        #[source]
        source: io::Error,
    },
    /// The Bundle path of a Bundle Config does not follow from its config path.
    #[error(transparent)]
    Mirror(#[from] AssetPathError),
    /// The walk of the config tree does not finish.
    #[error(transparent)]
    Walk(#[from] CookError),
    /// The Asset Script does not declare the Bundles of the project.
    #[error(transparent)]
    Script(Box<ScriptError>),
    /// The Asset Script declares no Bundle of the Bundle Name.
    #[error("the Asset Script {script} declares no Bundle named {name}")]
    UnknownBundle {
        /// The Bundle Name that the caller names.
        name: String,
        /// The Asset Script that declares the plan.
        script: VfsPath,
    },
    /// A Bundle Name does not read as a virtual path.
    #[error(
        "the Bundle Name {name} does not read as a virtual path, which holds only the bytes a-z, 0-9, '.', '_' and '-': {source}"
    )]
    Invalid {
        /// The Bundle Name that the command line names.
        name: String,
        /// The reason the name does not read as a virtual path.
        #[source]
        source: vfs::PathError,
    },
    /// A Bundle Name answers no Bundle Config.
    #[error("no Bundle Config answers the name {name}, which reads as {config}")]
    Unknown {
        /// The Bundle Name that the command line names.
        name: String,
        /// The config path that the name reads as.
        config: VfsPath,
    },
    /// A Bundle Config does not read.
    #[error("the Bundle Config {path} does not read: {source}")]
    Read {
        /// The config path.
        path: VfsPath,
        /// The reason the file does not read.
        #[source]
        source: io::Error,
    },
    /// A Bundle does not open, so the command cannot tell what it holds.
    #[error("the Bundle {path} does not open: {source}")]
    Unreadable {
        /// The Bundle that does not open.
        path: VfsPath,
        /// The reason that it does not open.
        #[source]
        source: Box<BundleError>,
    },
    /// Neither artifact of a Bundle lies in the Output Tree.
    #[error("no Bundle lies at {path}, as a Bundle file or as a Debug Bundle")]
    Missing {
        /// The Bundle path that holds neither artifact.
        path: VfsPath,
    },
    /// The artifact of a Bundle that the caller asks for does not lie in the
    /// Output Tree.
    #[error("no {artifact} lies at {path}")]
    NoArtifact {
        /// The Bundle path that holds no such artifact.
        path: VfsPath,
        /// The artifact that the caller asks for.
        artifact: Artifact,
    },
    /// No Bundle of the Output Tree holds a Member of the name.
    #[error("no Bundle of the Output Tree holds a Member named {name}")]
    NoMember {
        /// The name that no Bundle answers.
        name: AssetName,
    },
    /// No Bundle of the Output Tree holds a Member of the Asset Id.
    #[error("no Bundle of the Output Tree holds a Member of the Asset Id {id}")]
    NoId {
        /// The Asset Id that no Bundle answers.
        id: AssetId,
    },
    /// Two Bundles of the Output Tree hold a Member of one name.
    #[error("two Bundles hold a Member named {name}: {first} and {second}")]
    NotUnique {
        /// The name that two Bundles answer.
        name: AssetName,
        /// The first Bundle that answers the name.
        first: VfsPath,
        /// The second Bundle that answers the name.
        second: VfsPath,
    },
    /// The operating system cannot watch a directory of the project.
    #[error("the directory {path} cannot be watched: {source}")]
    Watch {
        /// The directory that the operating system cannot watch.
        path: VfsPath,
        /// The reason that it cannot watch the directory.
        #[source]
        source: io::Error,
    },
    /// The Bundle that the caller names holds no such Member.
    #[error("the Bundle {path} holds no Member named {name}")]
    UnknownMember {
        /// The Bundle that the command reads.
        path: VfsPath,
        /// The Member that it does not hold.
        name: AssetName,
    },
}

impl From<ScriptError> for ToolError {
    fn from(error: ScriptError) -> Self {
        Self::Script(Box::new(error))
    }
}
