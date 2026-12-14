// SPDX-License-Identifier: GPL-3.0-or-later

//! The plan of a cook: the Bundles that the Asset Script declares, the Root
//! Assets that each Bundle resolves, and the invariants that hold across the
//! whole project.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use assets::file::EXTENSION as ASSET_EXTENSION;
use assets::{AssetId, debug};
use vfs::{Vfs, VfsPath};

use crate::{bundle::RootAsset, script::ScriptBundle};

use super::{
    CookError,
    path::{child, extension_of},
};

/// The walk over the Output Tree.
///
/// The walk is the one place that reads the Output Tree as a cabinet of Bundle
/// Artifacts: it knows that a Debug Bundle is a directory that holds a Name
/// Index and that a Bundle file carries the extension of a Bundle, so a tool
/// that lists the Bundles of the Output Tree reads them here and restates no
/// rule of the output layout.
#[derive(Debug)]
pub struct OutputTree<'a> {
    vfs: &'a Vfs,
    output_root: &'a VfsPath,
}

impl<'a> OutputTree<'a> {
    /// Creates the walk over the Output Tree at `output_root`.
    #[must_use]
    pub fn new(vfs: &'a Vfs, output_root: &'a VfsPath) -> Self {
        Self { vfs, output_root }
    }

    /// Returns the Bundle path of every Bundle that the Output Tree holds, in
    /// both of its forms, ascending by path.
    ///
    /// A Debug Bundle is a directory that holds a Name Index, so the walk reports
    /// the Bundle path of that directory and not the directory itself, and a name
    /// reaches the same Bundle whichever form of it lies in the Output Tree.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when a directory of the Output Tree does not list,
    /// or when a path that it holds does not name a virtual path.
    pub fn bundles(&self) -> Result<Vec<VfsPath>, CookError> {
        let mut found = BTreeSet::new();
        self.walk(self.output_root, &mut found)?;
        Ok(found
            .into_iter()
            .filter(|path| extension_of(path) == Some(ASSET_EXTENSION))
            .collect())
    }

    /// Collects every file that lies below `directory` into `found`, and the
    /// Bundle path of every directory that holds a Debug Bundle.
    fn walk(&self, directory: &VfsPath, found: &mut BTreeSet<VfsPath>) -> Result<(), CookError> {
        let entries = match self.vfs.read_dir(directory) {
            Ok(entries) => entries,
            Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(source) => {
                return Err(CookError::List {
                    path: directory.clone(),
                    source,
                });
            }
        };

        for entry in entries {
            let path = child(directory, &entry.name)?;
            if entry.is_dir {
                if debug::holds(self.vfs, &path) {
                    let text = format!("{}.{ASSET_EXTENSION}", path.as_str());
                    let bundle = VfsPath::new(&text)
                        .map_err(|source| CookError::Path { path: text, source })?;
                    found.insert(bundle);
                }
                self.walk(&path, found)?;
            } else {
                found.insert(path);
            }
        }
        Ok(())
    }
}

/// One Bundle of a plan and the two forms that it becomes.
///
/// The Asset Script names a Bundle by its Bundle Name, and that name decides the
/// file and the Debug Bundle directory below the Output Tree. One value names the
/// Bundle, the file that declares it, and both of the files that a cook writes
/// for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mirror {
    name: String,
    script: VfsPath,
    output: VfsPath,
    debug: VfsPath,
}

impl Mirror {
    /// Returns the Bundle Name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the Asset Script that declares the Bundle.
    #[must_use]
    pub fn script(&self) -> &VfsPath {
        &self.script
    }

    /// Returns the Bundle file that the Bundle Name becomes.
    #[must_use]
    pub fn output(&self) -> &VfsPath {
        &self.output
    }

    /// Returns the Debug Bundle directory that the Bundle Name becomes.
    #[must_use]
    pub fn debug(&self) -> &VfsPath {
        &self.debug
    }
}

/// One Bundle of a plan: the Bundle Name that declares it, and the Root Assets
/// that it declares.
pub(super) struct Bundle {
    /// The Bundle Name, the Asset Script, and the two forms that it becomes.
    pub(super) mirror: Mirror,
    /// The Root Assets of the Bundle, in name order.
    pub(super) roots: Vec<RootAsset>,
}

impl Bundle {
    /// Returns the path of the form that a cook of `mode` writes for this
    /// bundle.
    pub(super) fn form(&self, mode: super::CookMode) -> &VfsPath {
        match mode {
            super::CookMode::Release => self.mirror.output(),
            super::CookMode::Debug => self.mirror.debug(),
        }
    }
}

/// Every Bundle that the Asset Script declares, resolved.
///
/// A plan holds no two Bundles that declare one Bundle Name, no two Roots that
/// declare one Root Asset name, and no bundle that declares two roots of one
/// Asset Id, so the build phase cannot give one name two assets and cannot give
/// one asset two payloads.
pub(super) struct Plan {
    /// The bundles, in Bundle Name order.
    pub(super) bundles: Vec<Bundle>,
}

impl Plan {
    /// Returns the plan of the Bundles that an Asset Script declares.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when a Bundle Name does not name a Bundle path,
    /// when two Bundles declare one root name, when one Bundle declares two
    /// roots of one Asset Id, or when a source does not resolve through the VFS
    /// and its Mounts.
    pub(super) fn from_script(
        vfs: &Vfs,
        script: &VfsPath,
        output_root: &VfsPath,
        declared: Vec<ScriptBundle>,
    ) -> Result<Self, CookError> {
        let mut bundles = Vec::with_capacity(declared.len());
        for bundle in declared {
            let (name, roots) = bundle.into_parts();
            let mirror = script_mirror(script, output_root, &name)?;
            for root in &roots {
                if let Err(error) = vfs.load(root.source()) {
                    return Err(CookError::UnservedSource {
                        source: root.source().clone(),
                        config: script.to_owned(),
                        error,
                    });
                }
            }
            bundles.push(Bundle { mirror, roots });
        }
        Self::new(bundles)
    }

    /// Returns the plan of `bundles`.
    ///
    /// # Errors
    ///
    /// Returns [CookError::RootName] when two Bundles declare one root name, and
    /// [CookError::AssetId] when one Bundle declares two roots of one Asset Id.
    fn new(bundles: Vec<Bundle>) -> Result<Self, CookError> {
        let mut names: BTreeMap<&str, &VfsPath> = BTreeMap::new();
        for bundle in &bundles {
            for root in &bundle.roots {
                if let Some(first) = names.insert(root.name(), bundle.mirror.script()) {
                    return Err(CookError::RootName {
                        name: root.name().to_owned(),
                        first: first.clone(),
                        second: bundle.mirror.script().clone(),
                    });
                }
            }
        }

        for bundle in &bundles {
            let mut ids: BTreeMap<AssetId, &str> = BTreeMap::new();
            for root in &bundle.roots {
                let id = root.id();
                if let Some(first) = ids.insert(id, root.name()) {
                    return Err(CookError::AssetId {
                        config: bundle.mirror.script().clone(),
                        id,
                        first: first.to_owned(),
                        second: root.name().to_owned(),
                    });
                }
            }
        }

        Ok(Self { bundles })
    }
}

/// Returns the Mirror of the Bundle that an Asset Script declares under `name`.
fn script_mirror(script: &VfsPath, output_root: &VfsPath, name: &str) -> Result<Mirror, CookError> {
    let root = output_root.as_str().trim_end_matches('/');
    let file = format!("{root}/{name}.{ASSET_EXTENSION}");
    let output = VfsPath::new(&file).map_err(|source| CookError::Path { path: file, source })?;
    let directory = format!("{root}/{name}");
    let debug = VfsPath::new(&directory).map_err(|source| CookError::Path {
        path: directory,
        source,
    })?;
    Ok(Mirror {
        name: name.to_owned(),
        script: script.to_owned(),
        output,
        debug,
    })
}
