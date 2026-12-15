// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle Names, Bundles and Mounts that one Asset Script run declares.

use std::sync::Arc;

use vfs::{Vfs, VfsPath};

use crate::bundle::RootAsset;

use super::BundleNameError;

/// A Bundle Name that an Asset Script declares with `build`.
///
/// A Bundle Name is an asset bundle name and not a path: it names one Bundle
/// and holds no path separator. The name resolves to the Bundle file and the
/// Debug Bundle below the Output Tree.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BundleName(String);

impl BundleName {
    /// Returns a Bundle Name of `name`.
    ///
    /// # Errors
    ///
    /// Returns a [BundleNameError] when `name` is empty, holds a path separator,
    /// or holds a byte that an asset bundle name cannot carry.
    pub fn new(name: impl AsRef<str>) -> Result<Self, BundleNameError> {
        let name = name.as_ref();
        if name.is_empty() {
            return Err(BundleNameError::Empty);
        }
        if name.contains('/') || name.contains('\\') {
            return Err(BundleNameError::Path {
                name: assets::AssetName::new(name),
            });
        }
        VfsPath::new(format!("/{name}")).map_err(|source| BundleNameError::Invalid {
            name: name.to_owned(),
            source,
        })?;
        Ok(Self(name.to_owned()))
    }

    /// Returns the text of the Bundle Name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for BundleName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl PartialEq<str> for BundleName {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

/// The declarations that one Asset Script run records, with its Bundles
/// resolved against the Processor Registry.
#[derive(Debug)]
pub struct ScriptPlan {
    pub(super) bundles: Vec<ScriptBundle>,
}

impl ScriptPlan {
    /// Returns the Bundles that the script declares, in Bundle Name order.
    #[must_use]
    pub fn bundles(&self) -> &[ScriptBundle] {
        &self.bundles
    }

    /// Returns the Bundle that the script declares under the Bundle Name
    /// `name`, when it declares one.
    #[must_use]
    pub fn bundle(&self, name: &str) -> Option<&ScriptBundle> {
        self.bundles
            .iter()
            .find(|bundle| bundle.name.as_str() == name)
    }

    /// Returns the Bundles that the script declares.
    pub(crate) fn into_bundles(self) -> Vec<ScriptBundle> {
        self.bundles
    }
}

/// One Asset Script run: the plan that its declarations make, and the VFS that
/// serves every source with its Mounts applied.
///
/// A caller executes the script once and keeps this value, so the cook, the
/// inspection and the validation read the same declarations and the same
/// mounted sources.
#[derive(Debug)]
pub struct PreparedScript {
    plan: ScriptPlan,
    vfs: Arc<Vfs>,
}

impl PreparedScript {
    /// Creates a prepared script from `plan` and the mounted `vfs`.
    pub(super) fn new(plan: ScriptPlan, vfs: Arc<Vfs>) -> Self {
        Self { plan, vfs }
    }

    /// Returns the plan that the script declares.
    #[must_use]
    pub fn plan(&self) -> &ScriptPlan {
        &self.plan
    }

    /// Returns the VFS that serves every source with the Mounts of the script
    /// applied.
    #[must_use]
    pub fn vfs(&self) -> &Arc<Vfs> {
        &self.vfs
    }

    /// Returns the Bundles that the script declares, in Bundle Name order.
    #[must_use]
    pub fn bundles(&self) -> &[ScriptBundle] {
        self.plan.bundles()
    }

    /// Returns the Bundle that the script declares under the Bundle Name
    /// `name`, when it declares one.
    #[must_use]
    pub fn bundle(&self, name: &str) -> Option<&ScriptBundle> {
        self.plan.bundle(name)
    }

    /// Splits the script run into the plan that it declares and the VFS that
    /// serves its sources.
    pub(crate) fn into_parts(self) -> (ScriptPlan, Arc<Vfs>) {
        (self.plan, self.vfs)
    }
}

/// One Bundle that an Asset Script declares, with its Root Assets resolved.
#[derive(Debug)]
pub struct ScriptBundle {
    pub(super) name: BundleName,
    pub(super) roots: Vec<RootAsset>,
}

impl ScriptBundle {
    /// Returns the Bundle Name that the script declares.
    #[must_use]
    pub fn name(&self) -> &BundleName {
        &self.name
    }

    /// Returns the Root Assets in name order.
    #[must_use]
    pub fn roots(&self) -> &[RootAsset] {
        &self.roots
    }

    /// Returns the Bundle Name and the Root Assets that belong to it.
    pub(crate) fn into_parts(self) -> (BundleName, Vec<RootAsset>) {
        (self.name, self.roots)
    }
}
