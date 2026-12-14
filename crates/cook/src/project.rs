// SPDX-License-Identifier: GPL-3.0-or-later

//! The project that a cook reads: one mount of the project root, and the config
//! root and the Output Tree below it.

use std::{io, path::Path, sync::Arc};

use assets_pipeline::bundle;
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
        let path = VfsPath::new(format!(
            "{}/{name}.{}",
            self.config_root.as_str(),
            bundle::EXTENSION
        ))
        .map_err(|source| ToolError::Invalid {
            name: name.to_owned(),
            source,
        })?;
        match self.vfs.load(&path) {
            Ok(_) => Ok(path),
            Err(source) if source.kind() == io::ErrorKind::NotFound => Err(ToolError::Unknown {
                name: name.to_owned(),
                config: path,
            }),
            Err(source) => Err(ToolError::Read { path, source }),
        }
    }
}
