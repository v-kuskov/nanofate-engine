// SPDX-License-Identifier: GPL-3.0-or-later

//! The project that a cook reads and that an inspection reports: one mount of
//! the project root, and the config root and the Output Tree below it.

use std::{fmt, io, path::Path, sync::Arc};

use assets::debug;
use assets_pipeline::bundle;
use assets_pipeline::cook::{Collect, CookError, OutputTree, debug_location, mirrored_path};
use assets_pipeline::processor::ProcessorRegistry;
use assets_pipeline::script::{self, ScriptPlan};
use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath, Watch};

use crate::ToolError;

/// The company directory that the virtual file system names itself with.
const COMPANY: &str = "nanofate";

/// The program directory that the virtual file system names itself with.
const GAME: &str = "cook";

/// The directory of Bundle Configs, below the project root.
const CONFIG_ROOT: &str = "/bundles";

/// The Output Tree, below the project root.
const OUTPUT_ROOT: &str = "/assets";

/// A project, mounted at the virtual path `/`.
///
/// One mount serves the Bundle Configs, the sources that they name and the
/// Output Tree, so the source of a Bundle Config resolves as its author wrote it.
#[derive(Debug)]
pub struct Project {
    vfs: Arc<Vfs>,
    config_root: VfsPath,
    script: Option<VfsPath>,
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
    /// lies there, so a missing named script fails when a command executes it.
    /// Without a script parameter, a project that holds no `assets.lua` keeps
    /// the Bundle Config path.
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
        let script_path = match script {
            Some(name) => VfsPath::new(format!("/{}", name.trim_start_matches('/')))?,
            None => VfsPath::new(format!("/{}", script::ASSET_SCRIPT))?,
        };
        let script = if script.is_some() {
            Some(script_path)
        } else {
            match vfs.load(&script_path) {
                Ok(_) => Some(script_path),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(_) => Some(script_path),
            }
        };

        Ok(Self {
            vfs: Arc::new(vfs),
            config_root: VfsPath::new(CONFIG_ROOT)?,
            script,
            output_root: VfsPath::new(OUTPUT_ROOT)?,
        })
    }

    /// Returns the virtual file system of the project.
    pub fn vfs(&self) -> &Arc<Vfs> {
        &self.vfs
    }

    /// Returns the directory of Bundle Configs.
    pub fn config_root(&self) -> &VfsPath {
        &self.config_root
    }

    /// Returns the Asset Script that declares the Bundles of the project, when
    /// the project root holds one.
    pub fn script(&self) -> Option<&VfsPath> {
        self.script.as_ref()
    }

    /// Returns the Mounts and Bundles that the Asset Script declares, resolved
    /// against the VFS and `registry`, or `None` when the project declares its
    /// Bundles through Bundle Configs.
    ///
    /// `debug` sets the `DEBUG` global of the Asset Script, so the plan holds the
    /// Processor Settings that its mode asks for.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the Asset Script does not declare a valid
    /// plan.
    pub fn script_plan(
        &self,
        registry: &ProcessorRegistry,
        debug: bool,
    ) -> Result<Option<ScriptPlan>, ToolError> {
        let Some(script) = &self.script else {
            return Ok(None);
        };
        script::execute(self.vfs(), script, registry, debug)
            .map(Some)
            .map_err(ToolError::from)
    }

    /// Returns the Bundle Names that `names` select, after refusing a name that
    /// a Bundle Config does not answer.
    ///
    /// An Asset Script names its Bundles itself, so the cook checks the names
    /// against the plan that the script declares.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when a name of a project of Bundle Configs does not
    /// answer a Bundle Config or does not read.
    pub fn select_names(&self, names: &[String]) -> Result<Vec<String>, ToolError> {
        if self.script.is_none() {
            let _ = self.configs(names)?;
        }
        Ok(names.to_vec())
    }

    /// Returns the Bundle path that the Bundle Name `name` reaches.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `name` does not name a Bundle path.
    pub fn output_path(&self, name: &str) -> Result<VfsPath, ToolError> {
        if self.script.is_some() {
            let root = self.output_root.as_str().trim_end_matches('/');
            let path = format!("{root}/{name}.{}", assets::file::EXTENSION);
            return VfsPath::new(&path).map_err(|source| ToolError::Invalid {
                name: name.to_owned(),
                source,
            });
        }
        Ok(self.bundle(name)?.1)
    }

    /// Returns the Output Tree.
    pub fn output_root(&self) -> &VfsPath {
        &self.output_root
    }

    /// Returns the walk over the config tree of the project, which resolves the
    /// Bundle and the Debug Bundle that each config becomes below the Output
    /// Tree.
    pub fn collect(&self) -> Collect<'_> {
        Collect::new(self.vfs(), self.config_root(), self.output_root())
    }

    /// Returns a watch on the project root, which reports every change below the
    /// Bundle Configs and the content of the project and no change below the
    /// Output Tree, which the cook writes.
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

    /// Returns the Bundle Config of every Bundle Name of `names`.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when a name does not name a virtual path, when a name
    /// answers no Bundle Config, or when a config that it names does not read.
    pub fn configs(&self, names: &[String]) -> Result<Vec<VfsPath>, ToolError> {
        names.iter().map(|name| self.config(name)).collect()
    }

    /// Returns the Bundle Config that the Bundle Name `name` reads as.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `name` does not name a virtual path, when no
    /// config answers it, or when the config that it names does not read.
    fn config(&self, name: &str) -> Result<VfsPath, ToolError> {
        let path = self.config_path(name)?;
        match self.vfs.load(&path) {
            Ok(_) => Ok(path),
            Err(source) if source.kind() == io::ErrorKind::NotFound => Err(ToolError::Unknown {
                name: name.to_owned(),
                config: path,
            }),
            Err(source) => Err(ToolError::Read { path, source }),
        }
    }

    /// Returns the path that the Bundle Name `name` reads as a Bundle Config,
    /// whether or not the config lies there.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `name` does not name a virtual path.
    fn config_path(&self, name: &str) -> Result<VfsPath, ToolError> {
        VfsPath::new(format!(
            "{}/{name}.{}",
            self.config_root.as_str(),
            bundle::EXTENSION
        ))
        .map_err(|source| ToolError::Invalid {
            name: name.to_owned(),
            source,
        })
    }

    /// Returns the Bundle Config and the Bundle path that the Bundle Name `name`
    /// reads as.
    ///
    /// The Bundle of a config mirrors the path of that config below the Output
    /// Tree, so a name reaches the same Bundle in every command.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `name` does not name a virtual path, or when
    /// the Bundle path does not follow from the config path.
    pub fn bundle(&self, name: &str) -> Result<(VfsPath, VfsPath), ToolError> {
        if let Some(script) = &self.script {
            let output = self.output_path(name)?;
            return Ok((script.clone(), output));
        }
        let config = self.config_path(name)?;
        let bundle = mirrored_path(&self.config_root, &self.output_root, &config)?;
        Ok((config, bundle))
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
        OutputTree::new(self.vfs(), self.output_root())
            .bundles()
            .map_err(|error| match error {
                CookError::List { path, source } => ToolError::List { path, source },
                error => ToolError::Walk(error),
            })
    }
}

/// One of the two artifacts that a cook writes for one Bundle Config.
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
