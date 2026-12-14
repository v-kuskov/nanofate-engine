// SPDX-License-Identifier: GPL-3.0-or-later

//! The Cook Selection: the Bundles that a cook builds.

use std::collections::BTreeSet;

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
    /// The Bundles whose Bundle Name the set holds.
    ///
    /// A selection that holds no Bundle Name builds nothing.
    Named(BTreeSet<String>),
}

impl CookSelection {
    /// Returns the selection of the Bundles that `names` names.
    pub fn named(names: impl IntoIterator<Item = String>) -> Self {
        Self::Named(names.into_iter().collect())
    }

    /// Returns whether a cook of this selection builds the Bundle that `name`
    /// names.
    #[must_use]
    pub fn holds(&self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Named(names) => names.contains(name),
        }
    }
}
