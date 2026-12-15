// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle Names, Bundles and Mounts that one Asset Script run declares.

use vfs::{Mount, VfsPath};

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

/// The declarations that one Asset Script run records, with its Mounts resolved
/// and its Bundles resolved against the Processor Registry.
#[derive(Debug)]
pub struct ScriptPlan {
    pub(super) bundles: Vec<ScriptBundle>,
    pub(super) mounts: Vec<Mount>,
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

    /// Returns the Mounts that the script declares, in declaration order.
    #[must_use]
    pub fn mounts(&self) -> &[Mount] {
        &self.mounts
    }

    /// Returns the Bundles that the script declares.
    pub(crate) fn into_bundles(self) -> Vec<ScriptBundle> {
        self.bundles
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
