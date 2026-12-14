// SPDX-License-Identifier: GPL-3.0-or-later

//! The project that a cook reads and that an inspection reports: one mount of
//! the project root, and the config root and the Output Tree below it.

use std::{collections::BTreeSet, io, path::Path, sync::Arc};

use assets::debug;
use assets::file::EXTENSION as ASSET_EXTENSION;
use assets_pipeline::bundle;
use assets_pipeline::cook::mirrored_path;
use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath};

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

    /// Returns the path of the Debug Bundle that lies beside the Bundle at
    /// `path`, or `None` when `path` names no Bundle file.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when that path does not name a virtual path.
    pub fn debug_path(path: &VfsPath) -> Result<Option<VfsPath>, ToolError> {
        let Some(text) = path
            .as_str()
            .strip_suffix(ASSET_EXTENSION)
            .and_then(|text| text.strip_suffix('.'))
        else {
            return Ok(None);
        };
        Ok(Some(VfsPath::new(text)?))
    }

    /// Returns whether the Output Tree holds the Bundle file at `path`.
    pub fn holds_file(&self, path: &VfsPath) -> bool {
        self.vfs.load(path).is_ok()
    }

    /// Returns whether the Output Tree holds the Debug Bundle beside `path`.
    pub fn holds_debug(&self, path: &VfsPath) -> bool {
        match Self::debug_path(path) {
            Ok(Some(directory)) => debug::holds(&self.vfs, &directory),
            Ok(None) | Err(_) => false,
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
