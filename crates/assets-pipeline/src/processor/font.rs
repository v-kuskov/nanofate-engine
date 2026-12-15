// SPDX-License-Identifier: GPL-3.0-or-later

//! The font processor: packs Font Content into a Font Asset and requests the
//! atlas Image Asset through the Dependency Context.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use assets::{AssetRef, FontAsset, Glyph as FontGlyph, ImageAssetPurpose, KernPair, blob_hash};
use fdsm::{
    bezier::{Point, Segment, scanline::FillRule},
    generate::generate_mtsdf,
    render::correct_sign_mtsdf,
    shape::{Contour, Shape},
    transform::Transform,
};
use image::{DynamicImage, RgbaImage};
use nalgebra::{Affine2, Matrix3};

use crate::{
    AssetProcessingError,
    content::{FontContent, ImageContent, OutlineCommand},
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

/// The largest number of Atlas Pages that the array layers of one Image Asset
/// holds: the Vulkan guarantee.
const MAX_LAYERS: u32 = 256;

/// The gap, in texels, between neighbouring Glyph rects of an atlas page.
const RECT_GAP: u16 = 2;

/// The largest number of Glyphs of a zone set that carries kerning pairs.
const KERNING_GLYPH_LIMIT: usize = 5000;

/// The edge colouring threshold, in radians of the sine of the corner angle,
/// that msdf-atlas-gen uses by default.
const EDGE_COLOR_THRESHOLD: f64 = 0.03;

/// The edge colouring seed, as msdf-atlas-gen uses by default.
const EDGE_COLOR_SEED: u64 = 69_441_337_420;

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
    commands: Vec<OutlineCommand>,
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
                commands: outline.commands().to_vec(),
            });
        }
        if cooked.is_empty() {
            log::error!("the zones of the font processor hold no glyph of the font");
            return Err(AssetProcessingError::Empty);
        }

        let range = derive_range(&cooked, units_per_em, size)?;
        let field_range_em = field_range_em(range, size);

        let placements = place(&cooked, units_per_em, size, range)?;
        let layers = 1 + placements
            .iter()
            .map(|placement| placement.layer)
            .max()
            .unwrap_or(0);
        let mut pages: Vec<RgbaImage> = (0..layers)
            .map(|_| RgbaImage::from_pixel(PAGE_SIZE, PAGE_SIZE, image::Rgba([0, 0, 0, 0])))
            .collect();
        for placement in &placements {
            let glyph = &cooked[placement.index];
            let field = glyph_field(
                glyph,
                units_per_em,
                size as f32,
                range as f32,
                placement.w,
                placement.h,
            );
            blit(&mut pages[placement.layer as usize], &field, placement);
        }
        let hash = pages_hash(&pages);
        let pages = pages.into_iter().map(DynamicImage::ImageRgba8).collect();
        let image = ImageContent::with_layers(pages);
        let image_settings = ImageSettings {
            purpose: ImageAssetPurpose::NonColor,
            mips: false,
            compression: false,
        };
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
            glyphs.push(FontGlyph {
                codepoint: glyph.codepoint,
                advance: glyph.advance,
                plane_bounds: [
                    placement.left,
                    placement.top,
                    placement.right,
                    placement.bottom,
                ],
                layer: placement.layer as u16,
                x: placement.x,
                y: placement.y,
                w: placement.w,
                h: placement.h,
            });
        }
        let highest = glyphs.last().map_or(0, |glyph| glyph.codepoint);
        let block_count = (highest >> FontAsset::BLOCK_SHIFT) as usize + 1;
        blocks.resize(block_count + 1, 0);
        let mut cursor = 0u32;
        for (block, slot) in blocks.iter_mut().enumerate().take(block_count) {
            let start = (block as u32) << FontAsset::BLOCK_SHIFT;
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
        if cooked.len() <= KERNING_GLYPH_LIMIT {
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
        }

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

/// Builds the Distance Field of one Glyph in the texel space of its field rect.
///
/// The Glyph box sits at the range offset of the rect on every side, and y
/// flips so that row 0 of the field is the top of the rect. The result is a
/// rect of `width` by `height` RGBA8 texels: the three MSDF channels and the
/// true SDF channel.
fn glyph_field(
    glyph: &Cooked,
    units_per_em: f32,
    size: f32,
    range: f32,
    width: u16,
    height: u16,
) -> RgbaImage {
    let [x_min, _, _, y_max] = glyph.bounds;
    let scale = f64::from(size / units_per_em);
    let range = f64::from(range);
    let translate_x = range - f64::from(x_min) * scale;
    let translate_y = range + f64::from(y_max) * scale;
    let affine = Affine2::from_matrix_unchecked(Matrix3::new(
        scale,
        0.0,
        translate_x,
        0.0,
        -scale,
        translate_y,
        0.0,
        0.0,
        1.0,
    ));
    let mut shape = Shape::<Contour> {
        contours: build_contours(&glyph.commands),
    };
    shape.transform(&affine);
    let colored = Shape::edge_coloring_simple(shape, EDGE_COLOR_THRESHOLD, EDGE_COLOR_SEED);
    let prepared = colored.prepare();
    let mut field = RgbaImage::new(u32::from(width), u32::from(height));
    generate_mtsdf(&prepared, range, &mut field);
    correct_sign_mtsdf(&mut field, &prepared, FillRule::Nonzero);
    field
}

/// Builds the contours of a Glyph from the stored outline commands.
fn build_contours(commands: &[OutlineCommand]) -> Vec<Contour> {
    let mut contours = Vec::new();
    let mut segments: Vec<Segment> = Vec::new();
    let mut start = Point::origin();
    let mut last = Point::origin();
    for command in commands {
        match *command {
            OutlineCommand::MoveTo { x, y } => {
                start = Point::new(f64::from(x), f64::from(y));
                last = start;
            }
            OutlineCommand::LineTo { x, y } => {
                let point = Point::new(f64::from(x), f64::from(y));
                push_segment(&mut segments, Segment::line(last, point));
                last = point;
            }
            OutlineCommand::QuadTo { x1, y1, x, y } => {
                let control = Point::new(f64::from(x1), f64::from(y1));
                let point = Point::new(f64::from(x), f64::from(y));
                push_segment(&mut segments, Segment::quad(last, control, point));
                last = point;
            }
            OutlineCommand::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let first = Point::new(f64::from(x1), f64::from(y1));
                let second = Point::new(f64::from(x2), f64::from(y2));
                let point = Point::new(f64::from(x), f64::from(y));
                push_segment(&mut segments, Segment::cubic(last, first, second, point));
                last = point;
            }
            OutlineCommand::Close => {
                if last != start {
                    push_segment(&mut segments, Segment::line(last, start));
                }
                let contour = Contour {
                    segments: std::mem::take(&mut segments),
                };
                contours.push(contour);
                last = start;
            }
        }
    }
    if !segments.is_empty() {
        contours.push(Contour { segments });
    }
    contours
}

/// Pushes a segment unless all of its points coincide, because the generator
/// divides by a zero segment length.
fn push_segment(segments: &mut Vec<Segment>, segment: Segment) {
    if segment.start() != segment.end() {
        segments.push(segment);
    }
}

/// Copies the field of one Glyph into its atlas page rect.
fn blit(page: &mut RgbaImage, field: &RgbaImage, placement: &Placement) {
    for row in 0..u32::from(placement.h) {
        for column in 0..u32::from(placement.w) {
            let texel = *field.get_pixel(column, row);
            page.put_pixel(
                u32::from(placement.x) + column,
                u32::from(placement.y) + row,
                texel,
            );
        }
    }
}

/// One Glyph placed on an atlas page.
struct Placement {
    index: usize,
    layer: u32,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
    left: f32,
    top: f32,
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
            .ok_or_else(|| AssetProcessingError::ZoneMissing {
                zone: ZoneName::new(name.clone()),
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
///
/// Rows fill the page width, and a row ends where the next rect does not fit.
/// A new Atlas Page starts when the next row does not fit the page height.
/// Fails when the Glyphs need more than the 256 array layers of an Image Asset.
fn place(
    cooked: &[Cooked],
    units_per_em: f32,
    size: u32,
    range: u32,
) -> Result<Vec<Placement>, AssetProcessingError> {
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
    let range_em = field_range_em(range, size);
    let size = size as f32;
    let gap = u32::from(RECT_GAP);
    let mut layer = 0u32;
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
            y += row_height + gap;
            row_height = 0;
        }
        if y + h > PAGE_SIZE {
            layer += 1;
            x = 0;
            y = 0;
            row_height = 0;
        }
        let left = (glyph.bounds[0] / units_per_em) - range_em;
        let top = (glyph.bounds[3] / units_per_em) + range_em;
        let right = left + w as f32 / size;
        let bottom = top - h as f32 / size;
        placements.push(Placement {
            index,
            layer,
            x: x as u16,
            y: y as u16,
            w: w as u16,
            h: h as u16,
            left,
            top,
            right,
            bottom,
        });
        x += w + gap;
        row_height = row_height.max(h);
    }
    let layers = layer + 1;
    if layers > MAX_LAYERS {
        return Err(AssetProcessingError::LayerLimit { layers });
    }
    placements.sort_by_key(|placement| cooked[placement.index].codepoint);
    Ok(placements)
}

/// Returns the Distance Range as an em fraction.
fn field_range_em(range: u32, size: u32) -> f32 {
    range as f32 / size as f32
}

/// Returns the hash of the atlas texel bytes of every page.
///
/// Two Font Assets with equal settings and equal zones cook equal pages, so
/// they name one atlas Image Asset. The pages hold the cooked bytes, so the
/// hash follows from the pixels and not from the source path.
fn pages_hash(pages: &[RgbaImage]) -> assets::BlobHash {
    let mut bytes = Vec::with_capacity(pages.len() * (PAGE_SIZE * PAGE_SIZE * 4) as usize);
    for page in pages {
        bytes.extend_from_slice(page.as_raw());
    }
    blob_hash(&bytes)
}
