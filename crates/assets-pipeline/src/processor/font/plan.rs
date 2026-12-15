// SPDX-License-Identifier: GPL-3.0-or-later

//! The font plan: which Glyphs the Zones cook, where each Glyph sits on the
//! Atlas Pages, the metrics and the kerning pairs, and the bake of the field
//! pages.

use std::collections::{BTreeMap, BTreeSet};

use assets::{AssetRef, FontAsset, Glyph, KernPair, Metrics};
use image::RgbaImage;

use super::{FontSettings, ZoneName, atlas::AtlasLayout, field, geometry::FieldGeometry};
use crate::{
    AssetProcessingError,
    content::{FontContent, OutlineCommand},
};

/// The cooked plan of one Font Asset: the field geometry, the Glyphs with the
/// outline commands of their fields, the metrics and the kerning pairs.
pub(super) struct FontPlan {
    /// The field geometry of the cook: the cooked em, the Distance Range and
    /// the field rect rule.
    pub(super) geometry: FieldGeometry,
    /// The number of Atlas Pages that the Glyphs occupy.
    pub(super) layers: u32,
    /// One item per Glyph, in codepoint order.
    pub(super) items: Vec<PlanItem>,
    /// The metrics of the Font Asset.
    pub(super) metrics: Metrics,
    /// The kerning pairs of the Font Asset.
    pub(super) kern: Vec<KernPair>,
}

/// One Glyph of the plan with the data that the bake needs.
pub(super) struct PlanItem {
    /// The Glyph record of the Font Asset.
    pub(super) glyph: Glyph,
    /// The box of the outline as left, bottom, right, top in font design
    /// units.
    pub(super) bounds: [f32; 4],
    /// The outline commands of the Glyph in font design units.
    pub(super) commands: Vec<OutlineCommand>,
}

/// One Glyph that the processor cooked, with its measuring data.
struct Cooked {
    codepoint: u32,
    advance: f32,
    bounds: [f32; 4],
    commands: Vec<OutlineCommand>,
}

impl FontPlan {
    /// Plans the cook of content with the settings.
    ///
    /// # Errors
    ///
    /// Returns an error when a Zone Range does not parse, when the zones hold
    /// no Glyph of the font, when a Glyph does not fit the field cell, when a
    /// field rect is larger than an Atlas Page, or when the rects need more
    /// than the layer limit of an Image Asset.
    pub(super) fn of(
        content: &FontContent,
        settings: &FontSettings,
    ) -> Result<Self, AssetProcessingError> {
        let size = settings.size.pixels_per_em();
        let zones = resolve_zones(&settings.zones)?;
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

        let boxes: Vec<(u32, [f32; 4])> = cooked
            .iter()
            .map(|glyph| (glyph.codepoint, glyph.bounds))
            .collect();
        let geometry = FieldGeometry::derive(&boxes, units_per_em, size)?;
        let rects: Vec<(u32, u16, u16)> = cooked
            .iter()
            .map(|glyph| {
                (
                    glyph.codepoint,
                    geometry.width(glyph.bounds) as u16,
                    geometry.height(glyph.bounds) as u16,
                )
            })
            .collect();
        let placements = AtlasLayout::place(&rects)?;
        let layers = AtlasLayout::layers(&placements);
        let mut items = Vec::with_capacity(placements.len());
        for (placement, glyph) in placements.iter().zip(cooked) {
            items.push(PlanItem {
                glyph: Glyph {
                    codepoint: glyph.codepoint,
                    advance: glyph.advance,
                    plane_bounds: geometry.plane_bounds(glyph.bounds, placement.w, placement.h),
                    layer: placement.layer as u16,
                    x: placement.x,
                    y: placement.y,
                    w: placement.w,
                    h: placement.h,
                },
                bounds: glyph.bounds,
                commands: glyph.commands,
            });
        }

        let space_advance = content
            .glyph_id(u32::from(' '))
            .and_then(|glyph| content.advance(glyph))
            .map_or(0.0, |advance| f32::from(advance) / units_per_em);
        let metrics = Metrics {
            ascender: f32::from(content.ascender()) / units_per_em,
            descender: f32::from(content.descender()) / units_per_em,
            line_gap: f32::from(content.line_gap()) / units_per_em,
            space_advance,
            field_range_em: geometry.field_range_em(),
        };
        let glyphs: Vec<Glyph> = items.iter().map(|item| item.glyph).collect();
        let kern = build_kern(content, &glyphs, units_per_em);

        Ok(Self {
            geometry,
            layers,
            items,
            metrics,
            kern,
        })
    }

    /// Builds the Font Asset of this plan with the Asset Ref of the atlas.
    pub(super) fn into_asset(self, atlas: AssetRef) -> FontAsset {
        let glyphs: Vec<Glyph> = self.items.into_iter().map(|item| item.glyph).collect();
        FontAsset::new(self.metrics, atlas, glyphs, self.kern)
    }
}

/// Bakes the field of every Glyph of the plan into its Atlas Page.
pub(super) fn bake(plan: &FontPlan) -> Vec<RgbaImage> {
    let mut pages = AtlasLayout::pages(plan.layers);
    for item in &plan.items {
        let field = field::glyph_field(
            &item.commands,
            plan.geometry.affine(item.bounds),
            f64::from(plan.geometry.range()),
            item.glyph.w,
            item.glyph.h,
        );
        field::blit(
            &mut pages[item.glyph.layer as usize],
            &field,
            item.glyph.x,
            item.glyph.y,
        );
    }
    pages
}

/// Builds the kerning pairs whose two Glyphs the cooked Glyphs hold.
fn build_kern(content: &FontContent, glyphs: &[Glyph], units_per_em: f32) -> Vec<KernPair> {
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
    kern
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
