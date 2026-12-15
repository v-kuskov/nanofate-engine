// SPDX-License-Identifier: GPL-3.0-or-later

//! The project that a cook reads and that an inspection reports: one mount of
//! the project root, the Asset Script, and the Output Tree below it.

use std::{fmt, path::Path, sync::Arc};

use assets::debug;
use assets_pipeline::cook::{CookError, CookMode, OutputTree, bundle_path, debug_location};
use assets_pipeline::processor::ProcessorRegistry;
use assets_pipeline::script::{self, BundleName, PreparedScript, ScriptError};
use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath, Watch};

use crate::ToolError;

/// The company directory that the virtual file system names itself with.
const COMPANY: &str = "nanofate";

/// The program directory that the virtual file system names itself with.
const GAME: &str = "cook";

/// The Output Tree, below the project root.
const OUTPUT_ROOT: &str = "/assets";

/// A project, mounted at the virtual path `/`.
///
/// One mount serves the Asset Script, the sources that its Root Declarations
/// name and the Output Tree, so a source resolves as its author wrote it.
#[derive(Debug)]
pub struct Project {
    vfs: Arc<Vfs>,
    script: VfsPath,
    output_root: VfsPath,
}

impl Project {
    /// Opens the physical directory `root` as the project.
    ///
    /// The Asset Script is `assets.lua` at the project root.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `root` is not an existing directory, when the
    /// virtual file system does not hold its own directories, or when a root of
    /// the project does not name a virtual path.
    pub fn open(root: &Path) -> Result<Self, ToolError> {
        Self::open_with_script(root, None)
    }

    /// Opens the physical directory `root` as the project, and uses the build
    /// script `script` in place of `assets.lua` at the project root.
    ///
    /// A script parameter names a file of the project whether or not the file
    /// lies there, so a missing script fails when a command executes it.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `root` is not an existing directory, when the
    /// virtual file system does not hold its own directories, or when a root of
    /// the project or the script parameter does not name a virtual path.
    pub fn open_with_script(root: &Path, script: Option<&str>) -> Result<Self, ToolError> {
        let source = DirSource::writable(root).map_err(|source| ToolError::Project {
            root: root.to_owned(),
            source,
        })?;
        let mut builder = Vfs::builder(COMPANY, GAME).map_err(ToolError::Home)?;
        builder.mount(Mount {
            point: MountPoint::new("/")?,
            sources: vec![Arc::new(source)],
        });

        let vfs = builder.build();
        let script = match script {
            Some(name) => VfsPath::new(format!("/{}", name.trim_start_matches('/')))?,
            None => VfsPath::new(format!("/{}", script::ASSET_SCRIPT))?,
        };

        Ok(Self {
            vfs: Arc::new(vfs),
            script,
            output_root: VfsPath::new(OUTPUT_ROOT)?,
        })
    }

    /// Returns the virtual file system of the project.
    pub fn vfs(&self) -> &Arc<Vfs> {
        &self.vfs
    }

    /// Returns the Asset Script that declares the Bundles of the project.
    pub fn script(&self) -> &VfsPath {
        &self.script
    }

    /// Executes the Asset Script in the Cook Mode `mode` and returns the plan
    /// that it declares, with the VFS that serves its sources with its Mounts
    /// applied.
    ///
    /// `mode` sets the `DEBUG` global of the Asset Script, so the plan holds the
    /// Processor Settings that its mode asks for.
    ///
    /// # Errors
    ///
    /// Returns a [ScriptError] when the Asset Script does not read, does not
    /// execute, or does not declare a valid plan.
    #[expect(
        clippy::result_large_err,
        reason = "the caller hands the script failure to the cook path, which owns the boxed error"
    )]
    pub fn execute_script(
        &self,
        registry: &ProcessorRegistry,
        mode: CookMode,
    ) -> Result<PreparedScript, ScriptError> {
        script::execute(self.vfs(), &self.script, registry, mode)
    }

    /// Returns the plan that the Asset Script declares in the Cook Mode `mode`,
    /// with the VFS that serves its sources with its Mounts applied.
    ///
    /// `mode` sets the `DEBUG` global of the Asset Script, so the plan holds the
    /// Processor Settings that its mode asks for.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the Asset Script does not read, does not
    /// execute, or does not declare a valid plan.
    pub fn script_plan(
        &self,
        registry: &ProcessorRegistry,
        mode: CookMode,
    ) -> Result<PreparedScript, ToolError> {
        self.execute_script(registry, mode).map_err(ToolError::from)
    }

    /// Returns the Bundle path that the Bundle Name `name` reaches.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the path of the Bundle does not hold a virtual
    /// path.
    pub fn output_path(&self, name: &BundleName) -> Result<VfsPath, ToolError> {
        bundle_path(&self.output_root, name).map_err(|error| match error {
            CookError::Path { source, .. } => ToolError::Path(source),
            error => ToolError::Walk(error),
        })
    }

    /// Returns the Output Tree.
    pub fn output_root(&self) -> &VfsPath {
        &self.output_root
    }

    /// Returns a watch on the project root, which reports every change below the
    /// Asset Script, the Build Scripts and the content of the project and no
    /// change below the Output Tree, which the cook writes.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the root does not name a virtual path, and when
    /// the operating system cannot watch the directory that backs it.
    pub fn watch(&self) -> Result<Watch, ToolError> {
        let root = VfsPath::new("/")?;
        self.vfs
            .watch(&root)
            .map(|watch| watch.ignoring(&self.output_root))
            .map_err(|source| ToolError::Watch { path: root, source })
    }

    /// Returns the location of the Debug Bundle of the Bundle at `path`, which
    /// is the path of that Bundle without its extension.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `path` names no Bundle file, or when the
    /// location does not name a virtual path.
    pub fn debug_path(path: &VfsPath) -> Result<VfsPath, ToolError> {
        debug_location(path).ok_or_else(|| ToolError::Missing { path: path.clone() })
    }

    /// Returns whether the Output Tree holds the Bundle file at `path`.
    pub fn holds_file(&self, path: &VfsPath) -> bool {
        self.vfs.load(path).is_ok()
    }

    /// Returns whether the Output Tree holds the Debug Bundle of the Bundle at
    /// `path`.
    pub fn holds_debug(&self, path: &VfsPath) -> bool {
        match Self::debug_path(path) {
            Ok(location) => debug::holds(&self.vfs, &location),
            Err(_) => false,
        }
    }

    /// Returns the Bundle path of every Bundle that the Output Tree holds, in
    /// both of its forms, ascending by path.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when a directory of the Output Tree does not list,
    /// or when a path that it holds does not name a virtual path.
    pub fn bundles(&self) -> Result<Vec<VfsPath>, ToolError> {
        OutputTree::new(self.vfs(), &self.output_root)
            .bundles()
            .map_err(|error| match error {
                CookError::List { path, source } => ToolError::List { path, source },
                error => ToolError::Walk(error),
            })
    }
}

/// One of the two artifacts that a cook writes for one Bundle.
///
/// The reader opens whatever lies at the path that it is given, so the artifact
/// that a command reads is the path that the command gives it: the tool names the
/// artifact, and holds the path algebra that reaches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Artifact {
    /// The Bundle file, which a Release cook writes.
    File,
    /// The Debug Bundle directory, which a Debug cook writes.
    Debug,
}

impl Artifact {
    /// Returns the name of the artifact, as a report prints it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::File => "Bundle file",
            Self::Debug => "Debug Bundle",
        }
    }

    /// Returns the path that the reader opens for the Bundle at `path`.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `path` names no Bundle, which no Bundle path of
    /// the project does.
    pub fn path(self, path: &VfsPath) -> Result<VfsPath, ToolError> {
        match self {
            Self::File => Ok(path.clone()),
            Self::Debug => Project::debug_path(path),
        }
    }

    /// Returns whether the Output Tree holds the artifact of the Bundle at `path`.
    pub fn holds(self, project: &Project, path: &VfsPath) -> bool {
        match self {
            Self::File => project.holds_file(path),
            Self::Debug => project.holds_debug(path),
        }
    }

    /// Returns the Cook Mode that writes the artifact.
    #[must_use]
    pub const fn mode(self) -> CookMode {
        match self {
            Self::File => CookMode::Release,
            Self::Debug => CookMode::Debug,
        }
    }
}

impl fmt::Display for Artifact {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// The Bundle Artifact that a command asks to read.
///
/// One type serves every command, so `--debug`, `--release` and `--both` mean one
/// thing wherever they are given, and one resolution answers which artifact the
/// command reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forms {
    /// The Debug Bundle when it lies there, and the Bundle file otherwise.
    Default,
    /// The Bundle file alone.
    File,
    /// The Debug Bundle alone.
    Debug,
    /// Both artifacts of the Bundle.
    Both,
}

impl Forms {
    /// Returns the form that the flags of a command line ask for.
    ///
    /// `--both` names both artifacts of a Bundle, so it wins over the two flags
    /// that name one, and a command line refuses it beside them.
    #[must_use]
    pub fn of(release: bool, debug: bool, both: bool) -> Self {
        if both {
            Self::Both
        } else if debug {
            Self::Debug
        } else if release {
            Self::File
        } else {
            Self::Default
        }
    }

    /// Returns the Cook Mode whose plan checks a request of this form, when the
    /// artifact that it asks for does not lie in the Output Tree.
    #[must_use]
    pub const fn fallback_mode(self) -> CookMode {
        match self {
            Self::Debug => CookMode::Debug,
            _ => CookMode::Release,
        }
    }

    /// Returns the artifacts that a command reads for the Bundle at `path`, in
    /// the order that it reads them.
    ///
    /// A form that the caller names is read whether or not it lies there, so an
    /// artifact that the Output Tree does not hold is a usage error and not a
    /// defect of the Bundle. A default read asks for no artifact of its own, so it
    /// answers the Debug Bundle when one lies there and the Bundle file otherwise.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when an artifact that the caller names does not lie
    /// in the Output Tree, and when neither artifact of a default read lies there.
    pub fn artifacts(self, project: &Project, path: &VfsPath) -> Result<Vec<Artifact>, ToolError> {
        match self {
            Self::File => Ok(vec![held(project, path, Artifact::File)?]),
            Self::Debug => Ok(vec![held(project, path, Artifact::Debug)?]),
            Self::Both => Ok(vec![
                held(project, path, Artifact::File)?,
                held(project, path, Artifact::Debug)?,
            ]),
            Self::Default if project.holds_debug(path) => Ok(vec![Artifact::Debug]),
            Self::Default if project.holds_file(path) => Ok(vec![Artifact::File]),
            Self::Default => Err(ToolError::Missing { path: path.clone() }),
        }
    }
}

/// Returns the Bundle Name that `name` names.
///
/// # Errors
///
/// Returns a [ToolError] when `name` is not an asset bundle name.
pub fn bundle_name(name: &str) -> Result<BundleName, ToolError> {
    BundleName::new(name).map_err(|source| ToolError::Invalid {
        name: name.to_owned(),
        source,
    })
}

/// Returns `artifact` of the Bundle at `path`.
///
/// # Errors
///
/// Returns a [ToolError] when the Output Tree does not hold `artifact`.
fn held(project: &Project, path: &VfsPath, artifact: Artifact) -> Result<Artifact, ToolError> {
    if artifact.holds(project, path) {
        Ok(artifact)
    } else {
        Err(ToolError::NoArtifact {
            path: path.clone(),
            artifact,
        })
    }
}
