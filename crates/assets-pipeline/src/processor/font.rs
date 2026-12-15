// SPDX-License-Identifier: GPL-3.0-or-later

//! The font processor: packs Font Content into a Font Asset and requests the
//! atlas Image Asset through the Dependency Context.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use assets::{AssetRef, FontAsset, Glyph as FontGlyph, ImageAssetPurpose, KernPair, blob_hash};
use image::{DynamicImage, RgbaImage};

use crate::{
    AssetProcessingError,
    content::{FontContent, ImageContent},
    dependency::{DependencyContext, Held, Request},
    processor::{
        ContentProcessor, ImageSettings,
        settings::{IntegerField, SettingsError, settings},
    },
};

/// The largest extent of the field cell of one Glyph, in texels.
const CELL_CAP: f32 = 48.0;

/// The smallest Distance Range, in texels, that keeps the field sharp.
const MIN_RANGE: u32 = 2;

/// The smallest pixels per em that the size setting accepts.
const MIN_SIZE: u32 = 8;

/// The largest pixels per em that the size setting accepts.
const MAX_SIZE: u32 = 40;

/// The extent of one atlas page, in texels.
const PAGE_SIZE: u32 = 1024;

/// The gap, in texels, between neighbouring Glyph rects of an atlas page.
const RECT_GAP: u16 = 2;

/// The fill of a placeholder atlas page, before the MDF generator lands.
const PLACEHOLDER_TEXEL: [u8; 4] = [128, 128, 128, 255];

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

/// One Glyph that the processor cooked, with its measuring data.
struct Cooked {
    codepoint: u32,
    advance: f32,
    bounds: [f32; 4],
}

impl ContentProcessor<FontContent, FontAsset> for FontProcessor {
    fn process(
        &self,
        content: Arc<FontContent>,
        dependencies: &mut DependencyContext,
    ) -> Result<FontAsset, AssetProcessingError> {
        let size = self.settings.size.pixels_per_em();
        let zones = resolve_zones(&self.settings.zones)?;
        let covered = |codepoint: u32| {
            content
                .glyph_id(codepoint)
                .is_some_and(|glyph| content.outline(glyph).is_some())
        };
        let mut codepoints = BTreeSet::new();
        for (name, zone) in &zones {
            if zone.iter().any(|&codepoint| covered(codepoint)) {
                codepoints.extend(zone.iter().copied());
            } else {
                log::warn!("the Zone {name} yields no Glyph and is dropped");
            }
        }
        let units_per_em = f32::from(content.units_per_em());

        let mut cooked = Vec::new();
        for codepoint in codepoints {
            let Some(glyph) = content.glyph_id(codepoint) else {
                continue;
            };
            let Some(outline) = content.outline(glyph) else {
                continue;
            };
            let bounds = outline.bounds();
            let advance = f32::from(content.advance(glyph).unwrap_or(0)) / units_per_em;
            cooked.push(Cooked {
                codepoint,
                advance,
                bounds,
            });
        }
        if cooked.is_empty() {
            log::error!("the zones of the font processor hold no glyph of the font");
            return Err(AssetProcessingError::Empty);
        }

        let range = derive_range(&cooked, units_per_em, size)?;
        let field_range_em = range as f32 / size as f32;

        let placements = place(&cooked, units_per_em, size, range);
        let layers = 1 + placements
            .iter()
            .map(|placement| usize::from(placement.layer))
            .max()
            .unwrap_or(0);
        let layer = DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            PAGE_SIZE,
            PAGE_SIZE,
            image::Rgba(PLACEHOLDER_TEXEL),
        ));
        let pages = (0..layers).map(|_| layer.clone()).collect();
        let image = ImageContent::with_layers(pages);
        let image_settings = ImageSettings {
            purpose: ImageAssetPurpose::NonColor,
            mips: false,
            compression: false,
        };
        let hash = blob_hash(&atlas_bytes(
            dependencies.source().as_str(),
            &self.settings.canonical(),
        ));
        let atlas: AssetRef = dependencies.import(Request::Content(Held::image(
            hash,
            "font_atlas",
            image,
            image_settings,
        )))?;

        let mut glyphs = Vec::with_capacity(placements.len());
        let mut blocks = Vec::new();
        for placement in &placements {
            let glyph = &cooked[placement.index];
            let left = (glyph.bounds[0] / units_per_em) - (range as f32 / size as f32);
            let top = (glyph.bounds[3] / units_per_em) + (range as f32 / size as f32);
            glyphs.push(FontGlyph {
                codepoint: glyph.codepoint,
                advance: glyph.advance,
                plane_bounds: [left, top, placement.right, placement.bottom],
                layer: placement.layer,
                x: placement.x,
                y: placement.y,
                w: placement.w,
                h: placement.h,
            });
        }
        let highest = glyphs.last().map_or(0, |glyph| glyph.codepoint);
        let block_count = (highest >> 6) as usize + 1;
        blocks.resize(block_count + 1, 0);
        let mut cursor = 0u32;
        for (block, slot) in blocks.iter_mut().enumerate().take(block_count) {
            let start = (block as u32) << 6;
            while (cursor as usize) < glyphs.len() && glyphs[cursor as usize].codepoint < start {
                cursor += 1;
            }
            *slot = cursor;
        }
        blocks[block_count] = glyphs.len() as u32;

        let space_advance = content
            .glyph_id(u32::from(' '))
            .and_then(|glyph| content.advance(glyph))
            .map_or(0.0, |advance| f32::from(advance) / units_per_em);

        let glyph_table: BTreeSet<u32> = glyphs.iter().map(|glyph| glyph.codepoint).collect();
        let codepoint_of: BTreeMap<u16, u32> = glyphs
            .iter()
            .filter_map(|glyph| {
                content
                    .glyph_id(glyph.codepoint)
                    .map(|id| (id, glyph.codepoint))
            })
            .collect();
        let mut kern = Vec::new();
        for pair in content.kerning() {
            let (Some(&left), Some(&right)) =
                (codepoint_of.get(&pair.left), codepoint_of.get(&pair.right))
            else {
                continue;
            };
            if !glyph_table.contains(&left) || !glyph_table.contains(&right) {
                continue;
            }
            kern.push(KernPair {
                left,
                right,
                value: f32::from(pair.value) / units_per_em,
            });
        }
        kern.sort_by_key(|pair| (pair.left, pair.right));

        Ok(FontAsset {
            ascender: f32::from(content.ascender()) / units_per_em,
            descender: f32::from(content.descender()) / units_per_em,
            line_gap: f32::from(content.line_gap()) / units_per_em,
            space_advance,
            field_range_em,
            atlas,
            blocks,
            glyphs,
            kern,
        })
    }
}

/// One Glyph placed on an atlas page.
struct Placement {
    index: usize,
    layer: u16,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
    right: f32,
    bottom: f32,
}

/// Resolves the zones table into the codepoints of every named Zone.
fn resolve_zones(
    zones: &BTreeMap<String, Option<String>>,
) -> Result<Vec<(String, BTreeSet<u32>)>, AssetProcessingError> {
    let mut resolved = Vec::with_capacity(zones.len());
    for (name, value) in zones {
        let text = value
            .as_deref()
            .ok_or_else(|| AssetProcessingError::ZoneRange {
                zone: name.clone(),
                text: String::new(),
            })?;
        let (start, end) = parse_zone(text, name)?;
        resolved.push((name.clone(), (start..=end).collect()));
    }
    Ok(resolved)
}

/// Parses one zone range text into the included codepoint bounds.
fn parse_zone(text: &str, zone: &str) -> Result<(u32, u32), AssetProcessingError> {
    let parse_one = |part: &str| -> Option<u32> {
        let hex = part.trim().strip_prefix("U+")?;
        u32::from_str_radix(hex, 16).ok()
    };
    let trimmed = text.trim();
    let (start, end) = match trimmed.split_once("..") {
        Some((start, end)) => (
            parse_one(start).ok_or_else(|| AssetProcessingError::ZoneRange {
                zone: zone.to_owned(),
                text: text.to_owned(),
            })?,
            parse_one(end).ok_or_else(|| AssetProcessingError::ZoneRange {
                zone: zone.to_owned(),
                text: text.to_owned(),
            })?,
        ),
        None => {
            let point = parse_one(trimmed).ok_or_else(|| AssetProcessingError::ZoneRange {
                zone: zone.to_owned(),
                text: text.to_owned(),
            })?;
            (point, point)
        }
    };
    if start > end {
        return Err(AssetProcessingError::ZoneRange {
            zone: zone.to_owned(),
            text: text.to_owned(),
        });
    }
    Ok((start, end))
}

/// Derives the Distance Range in texels from the worst glyph box and the size.
fn derive_range(
    cooked: &[Cooked],
    units_per_em: f32,
    size: u32,
) -> Result<u32, AssetProcessingError> {
    let mut worst = 0.0f32;
    let mut worst_codepoint = 0u32;
    for glyph in cooked {
        let width = (glyph.bounds[2] - glyph.bounds[0]) / units_per_em;
        let height = (glyph.bounds[3] - glyph.bounds[1]) / units_per_em;
        let extent = width.max(height);
        if extent > worst {
            worst = extent;
            worst_codepoint = glyph.codepoint;
        }
    }
    let cell = (worst * size as f32).ceil();
    let available = (CELL_CAP - cell).max(0.0);
    let range = (available / 2.0).floor() as i64;
    if range < i64::from(MIN_RANGE) {
        log::error!(
            "the Glyph U+{worst_codepoint:04X} does not fit the 48 texel cell at size {size}"
        );
        return Err(AssetProcessingError::DistanceRange {
            codepoint: worst_codepoint,
            size,
        });
    }
    Ok(range as u32)
}

/// Places every Glyph on an atlas page, shelf packing sorted by rect height.
fn place(cooked: &[Cooked], units_per_em: f32, size: u32, range: u32) -> Vec<Placement> {
    let mut order: Vec<usize> = (0..cooked.len()).collect();
    order.sort_by(|&left, &right| {
        let height =
            |index: usize| (cooked[index].bounds[3] - cooked[index].bounds[1]) / units_per_em;
        height(right)
            .partial_cmp(&height(left))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| cooked[left].codepoint.cmp(&cooked[right].codepoint))
    });
    let mut placements = Vec::with_capacity(cooked.len());
    let size = size as f32;
    let range_f = range as f32;
    let mut x = 0u32;
    let mut y = 0u32;
    let mut row_height = 0u32;
    for index in order {
        let glyph = &cooked[index];
        let width_em = (glyph.bounds[2] - glyph.bounds[0]) / units_per_em;
        let height_em = (glyph.bounds[3] - glyph.bounds[1]) / units_per_em;
        let w = ((width_em * size).ceil() as u32 + range * 2).max(1);
        let h = ((height_em * size).ceil() as u32 + range * 2).max(1);
        if x + w > PAGE_SIZE {
            x = 0;
            y += row_height + u32::from(RECT_GAP);
            row_height = 0;
        }
        let gap = u32::from(RECT_GAP);
        if y + h > PAGE_SIZE {
            log::warn!("the atlas page is full; the remaining Glyphs are dropped");
            break;
        }
        let left = (glyph.bounds[0] / units_per_em) - range_f / size;
        let top = (glyph.bounds[3] / units_per_em) + range_f / size;
        let right = left + w as f32 / size;
        let bottom = top - h as f32 / size;
        placements.push(Placement {
            index,
            layer: 0,
            x: x as u16,
            y: y as u16,
            w: w as u16,
            h: h as u16,
            right,
            bottom,
        });
        x += w + gap;
        row_height = row_height.max(h);
    }
    placements.sort_by_key(|placement| cooked[placement.index].codepoint);
    placements
}

/// Returns a stable byte string that names the atlas of one font cook.
fn atlas_bytes(source: &str, canonical: &str) -> Vec<u8> {
    format!("font_atlas;{source};{canonical}").into_bytes()
}
