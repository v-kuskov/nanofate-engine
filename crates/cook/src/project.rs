// SPDX-License-Identifier: GPL-3.0-or-later

//! The project that a cook reads and that an inspection reports: one mount of
//! the project root, and the config root and the Output Tree below it.

use std::{collections::BTreeSet, fmt, io, path::Path, sync::Arc};

use assets::debug;
use assets::file::EXTENSION as ASSET_EXTENSION;
use assets_pipeline::bundle;
use assets_pipeline::cook::mirrored_path;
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
    output_root: VfsPath,
}

impl Project {
    /// Opens the physical directory `root` as the project.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `root` is not an existing directory, when the
    /// virtual file system does not hold its own directories, or when a root of
    /// the project does not name a virtual path.
    pub fn open(root: &Path) -> Result<Self, ToolError> {
        let source = DirSource::writable(root).map_err(|source| ToolError::Project {
            root: root.to_owned(),
            source,
        })?;
        let mut builder = Vfs::builder(COMPANY, GAME).map_err(ToolError::Home)?;
        builder.mount(Mount {
            point: MountPoint::new("/")?,
            sources: vec![Arc::new(source)],
        });

        Ok(Self {
            vfs: Arc::new(builder.build()),
            config_root: VfsPath::new(CONFIG_ROOT)?,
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

    /// Returns the Output Tree.
    pub fn output_root(&self) -> &VfsPath {
        &self.output_root
    }

    /// Returns a watch on the project root, which reports every change below the
    /// Bundle Configs and the content of the project.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the root does not name a virtual path, and when
    /// the operating system cannot watch the directory that backs it.
    pub fn watch(&self) -> Result<Watch, ToolError> {
        let root = VfsPath::new("/")?;
        self.vfs
            .watch(&root)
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
        let Some(text) = path
            .as_str()
            .strip_suffix(ASSET_EXTENSION)
            .and_then(|text| text.strip_suffix('.'))
        else {
            return Err(ToolError::Missing { path: path.clone() });
        };
        Ok(VfsPath::new(text)?)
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
        let mut found = BTreeSet::new();
        self.walk(&self.output_root, &mut found)?;
        Ok(found
            .into_iter()
            .filter(|path| path.as_str().ends_with(&format!(".{ASSET_EXTENSION}")))
            .collect())
    }

    /// Returns the config path and the Bundle path of every Bundle Config of the
    /// project, ascending by config path.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when a directory of the config root does not list,
    /// when a path that it holds does not name a virtual path, or when a Bundle
    /// path does not follow from a config path.
    pub fn plans(&self) -> Result<Vec<(VfsPath, VfsPath)>, ToolError> {
        let mut found = BTreeSet::new();
        self.walk(&self.config_root, &mut found)?;
        found
            .into_iter()
            .filter(|path| path.as_str().ends_with(&format!(".{}", bundle::EXTENSION)))
            .map(|config| {
                let bundle = mirrored_path(&self.config_root, &self.output_root, &config)?;
                Ok((config, bundle))
            })
            .collect()
    }

    /// Collects every file that lies below `directory` into `found`, and the
    /// Bundle path of every directory that holds a Debug Bundle.
    ///
    /// A Debug Bundle is a directory that holds a Name Index, so the walk reports
    /// the Bundle path of that directory and not the directory itself, and a name
    /// reaches the same Bundle whichever form of it lies in the Output Tree.
    fn walk(&self, directory: &VfsPath, found: &mut BTreeSet<VfsPath>) -> Result<(), ToolError> {
        let entries = match self.vfs.read_dir(directory) {
            Ok(entries) => entries,
            Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(source) => {
                return Err(ToolError::List {
                    path: directory.clone(),
                    source,
                });
            }
        };

        for entry in entries {
            let path = child(directory, &entry.name)?;
            if entry.is_dir {
                if debug::holds(&self.vfs, &path) {
                    found.insert(VfsPath::new(format!(
                        "{}.{ASSET_EXTENSION}",
                        path.as_str()
                    ))?);
                }
                self.walk(&path, found)?;
            } else {
                found.insert(path);
            }
        }
        Ok(())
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

/// Returns the path of the entry `name` in `directory`.
///
/// # Errors
///
/// Returns a [ToolError] when the path does not name a virtual path.
fn child(directory: &VfsPath, name: &str) -> Result<VfsPath, ToolError> {
    let path = if directory.as_str() == "/" {
        format!("/{name}")
    } else {
        format!("{}/{name}", directory.as_str())
    };
    Ok(VfsPath::new(path)?)
}
