// SPDX-License-Identifier: GPL-3.0-or-later

//! The Cook Mode: the property of one cook that selects the form that it writes
//! and the payload variants that its processors produce.

use assets::Asset;
use assets::file::{CookedAssetData, PackError};

/// The form that a cook writes for every Bundle Config, and the payload variants
/// that its processors produce.
///
/// The mode reaches every processor and no Asset Id, so one Member carries one
/// id under both modes and different bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CookMode {
    /// Writes the Bundle of every config, and stores every payload the way its
    /// asset type asks.
    #[default]
    Release,
    /// Writes the Debug Bundle of every config, and stores every payload as it
    /// stands.
    Debug,
}

impl CookMode {
    /// Returns whether a cook of this mode stores block-compressed Texel Data
    /// when the settings of an image ask for compression.
    ///
    /// The Mip Levels that the settings name stand in both modes, so only the
    /// Texel Format differs.
    #[must_use]
    pub fn block_compresses_texel_data(self) -> bool {
        matches!(self, Self::Release)
    }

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
