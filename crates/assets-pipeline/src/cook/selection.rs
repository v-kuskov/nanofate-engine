// SPDX-License-Identifier: GPL-3.0-or-later

//! The Cook Selection: the Bundles that a cook builds.

use std::collections::BTreeSet;

use vfs::VfsPath;

/// The Bundles that a cook builds.
///
/// A cook collects every Bundle Config of the project into one plan, because the
/// sweep keeps every Bundle that the plan names and would delete every Bundle
/// that it does not. Only the build phase takes the selection, so a cook that
/// names one Bundle builds that Bundle and still leaves every other file of the
/// Output Tree as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CookSelection {
    /// Every Bundle of the project.
    #[default]
    All,
    /// The Bundles whose Bundle Config the set holds.
    ///
    /// A selection that holds no config builds nothing.
    Named(BTreeSet<VfsPath>),
}

impl CookSelection {
    /// Returns the selection of the Bundle Configs that `configs` names.
    pub fn named(configs: impl IntoIterator<Item = VfsPath>) -> Self {
        Self::Named(configs.into_iter().collect())
    }

    /// Returns whether a cook of this selection builds the Bundle that `config`
    /// declares.
    #[must_use]
    pub fn holds(&self, config: &VfsPath) -> bool {
        match self {
            Self::All => true,
            Self::Named(configs) => configs.contains(config),
        }
    }
}
