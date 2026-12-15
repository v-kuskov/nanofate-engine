// SPDX-License-Identifier: GPL-3.0-or-later

//! The Cook Mode: the property of one cook that selects the artifact form that
//! it writes and how that artifact stores a payload.

use assets::Asset;
use assets::file::{CookedAssetData, PackError};

/// The form that a cook writes for every Bundle, and how the Debug Bundle stores
/// a payload.
///
/// The mode reaches no processor and no Asset Id: a processor chooses the format
/// from its settings alone, so one Member carries one id under both modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CookMode {
    /// Writes the Bundle of every Bundle, and stores every payload the way its
    /// asset type asks.
    #[default]
    Release,
    /// Writes the Debug Bundle of every Bundle, and stores every payload as it
    /// stands.
    Debug,
}

impl CookMode {
    /// Returns the text that the Bundle Record stores for this mode.
    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Debug => "debug",
        }
    }

    /// Returns the Cook Mode that `name` spells, and `None` when it spells none.
    #[must_use]
    pub(super) fn of(name: &str) -> Option<Self> {
        match name {
            "release" => Some(Self::Release),
            "debug" => Some(Self::Debug),
            _ => None,
        }
    }

    /// Serializes `asset` into the payload that this mode writes.
    ///
    /// A Debug cook stores a payload as it stands, so a type that asks for
    /// another storage still reaches a Debug Mode Asset uncompressed.
    ///
    /// # Errors
    ///
    /// Returns a [PackError] when `asset` does not serialize into memory, or when
    /// a Release cook does not compress the payload.
    pub fn data<A: Asset>(self, asset: &A) -> Result<CookedAssetData, PackError> {
        match self {
            Self::Release => CookedAssetData::new(asset),
            Self::Debug => CookedAssetData::stored(asset),
        }
    }
}
