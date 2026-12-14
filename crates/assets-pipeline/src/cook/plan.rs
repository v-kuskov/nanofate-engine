// SPDX-License-Identifier: GPL-3.0-or-later

//! The plan of a cook: the Bundles that the Asset Script declares, the Root
//! Assets that each Bundle resolves, and the invariants that hold across the
//! whole project.

use std::{collections::BTreeSet, io};

use assets::debug;
use assets::file::EXTENSION as ASSET_EXTENSION;
use vfs::{Vfs, VfsPath};

use crate::{
    bundle::RootAsset,
    script::{BundleName, ScriptBundle},
};

use super::{
    CookError,
    path::{bundle_path, child, debug_location, extension_of},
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
    name: BundleName,
    script: VfsPath,
    output: VfsPath,
    debug: VfsPath,
}

impl Mirror {
    /// Returns the Bundle Name.
    #[must_use]
    pub fn name(&self) -> &BundleName {
        &self.name
    }

    /// Returns the Mirror of the Bundle Name `name` that `script` declares
    /// below `output_root`.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when the path of the Bundle or of its Debug Bundle
    /// does not hold a virtual path.
    pub fn new(
        name: &BundleName,
        script: &VfsPath,
        output_root: &VfsPath,
    ) -> Result<Self, CookError> {
        let output = bundle_path(output_root, name)?;
        let debug = debug_location(&output).expect("a Bundle path ends with the Bundle extension");
        Ok(Self {
            name: name.clone(),
            script: script.clone(),
            output,
            debug,
        })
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
    /// The Asset Script resolves every Bundle, Root Asset name and Asset Id
    /// invariant before it answers its plan, so this construction adds the
    /// output locations and checks that every source resolves through the VFS
    /// and its Mounts.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when a Bundle path does not hold a virtual path,
    /// or when a source does not resolve through the VFS and its Mounts.
    pub(super) fn from_script(
        vfs: &Vfs,
        script: &VfsPath,
        output_root: &VfsPath,
        declared: Vec<ScriptBundle>,
    ) -> Result<Self, CookError> {
        let mut bundles = Vec::with_capacity(declared.len());
        for bundle in declared {
            let (name, roots) = bundle.into_parts();
            let mirror = Mirror::new(&name, script, output_root)?;
            for root in &roots {
                if let Err(error) = vfs.load(root.source()) {
                    return Err(CookError::UnservedSource {
                        source: root.source().clone(),
                        script: script.to_owned(),
                        error,
                    });
                }
            }
            bundles.push(Bundle { mirror, roots });
        }
        Ok(Self { bundles })
    }
}
