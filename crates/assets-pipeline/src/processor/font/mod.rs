// SPDX-License-Identifier: GPL-3.0-or-later

//! The font processor: packs Font Content into a Font Asset and requests the
//! atlas Image Asset through the Dependency Context.

use std::sync::Arc;

use assets::{AssetRef, FontAsset};
use image::DynamicImage;

use crate::{
    AssetProcessingError,
    content::{FontContent, ImageContent},
    dependency::{DependencyContext, Held, Request},
    processor::{
        ContentProcessor,
        settings::{IntegerField, SettingsError, settings},
    },
};

mod atlas;
mod field;
mod geometry;
mod plan;

/// The smallest pixels per em that the size setting accepts.
const MIN_SIZE: u32 = 8;

/// The largest pixels per em that the size setting accepts.
const MAX_SIZE: u32 = 40;

/// The name of one Zone of the font processor settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneName(String);

impl ZoneName {
    /// Returns a Zone Name of `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Returns the text of the Zone Name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ZoneName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The pixels per em that the font processor bakes the outlines at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontSize(u32);

impl FontSize {
    /// Creates a size in pixels per em.
    ///
    /// Returns None when the size lies outside 8 through 40.
    #[must_use]
    pub fn new(pixels_per_em: u32) -> Option<Self> {
        (MIN_SIZE..=MAX_SIZE)
            .contains(&pixels_per_em)
            .then_some(Self(pixels_per_em))
    }

    /// Returns the size in pixels per em.
    #[must_use]
    pub fn pixels_per_em(self) -> u32 {
        self.0
    }
}

impl IntegerField for FontSize {
    fn of_integer(processor: &'static str, key: &str, number: i64) -> Result<Self, SettingsError> {
        let size =
            u32::try_from(number).map_err(|_| SettingsError::out_of_range(processor, key))?;
        FontSize::new(size).ok_or_else(|| SettingsError::out_of_range(processor, key))
    }

    fn canonical(&self) -> String {
        self.0.to_string()
    }
}

settings! {
    /// The Processor Settings of the font processor.
    #[derive(Debug, Clone, PartialEq, Eq)]
    FontSettings("font") {
        /// The pixels per em that the processor bakes the outlines at.
        size: integer { min: MIN_SIZE as i64, max: MAX_SIZE as i64 } as FontSize,
        /// The named Unicode Zones that the Font Asset holds Glyphs for.
        zones: table,
        /// Whether the processor corrects the error of the Distance Field.
        correct_error: bool,
    }
}

/// Turns Font Content into a Font Asset and requests its atlas Image Asset.
#[derive(Debug, Clone)]
pub struct FontProcessor {
    settings: FontSettings,
}

impl FontProcessor {
    /// Creates a processor that packs Font Content with settings.
    #[must_use]
    pub fn new(settings: FontSettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<FontContent, FontAsset> for FontProcessor {
    fn process(
        &self,
        content: Arc<FontContent>,
        dependencies: &mut DependencyContext,
    ) -> Result<FontAsset, AssetProcessingError> {
        let plan = plan::FontPlan::of(&content, &self.settings, self.settings.correct_error)?;
        let pages = plan::bake(&plan);
        let hash = atlas::pages_hash(&pages);
        let image =
            ImageContent::with_layers(pages.into_iter().map(DynamicImage::ImageRgba8).collect());
        let atlas: AssetRef = dependencies.import(Request::Content(Held::image(
            hash,
            "font_atlas",
            image,
            atlas::image_settings(),
        )))?;
        Ok(plan.into_asset(atlas))
    }
}
