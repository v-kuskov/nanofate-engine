// SPDX-License-Identifier: GPL-3.0-or-later

//! The font plan: which Glyphs the Zones cook, where each Glyph sits on the
//! Atlas Pages, the metrics and the kerning pairs, and the bake of the field
//! pages.

use std::collections::{BTreeMap, BTreeSet};

use assets::{AssetRef, FontAsset, Glyph, ImageAsset, KernPair, Metrics};
use fdsm::shape::Contour;
use image::RgbaImage;

use super::{FontSettings, ZoneName, atlas, field, geometry::FieldGeometry};
use crate::{
    AssetProcessingError,
    content::{FontContent, Outline},
};

/// The cooked plan of one Font Asset: the field geometry, the Glyphs with the
/// outline commands of their fields, the metrics and the kerning pairs.
pub(super) struct FontPlan {
    /// The field geometry of the cook: the cooked em, the Distance Range and
    /// the field rect rule.
    pub(super) geometry: FieldGeometry,
    /// Whether the bake corrects the error of the Distance Field.
    pub(super) correct_error: bool,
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
    /// The contours of the Glyph in font design units.
    pub(super) contours: Vec<Contour>,
}

/// One Glyph of the font that the zones select, before the field geometry
/// gives it a field rect.
struct Draft {
    codepoint: u32,
    glyph_id: u16,
    advance: f32,
    bounds: [f32; 4],
    contours: Vec<Contour>,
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
        correct_error: bool,
    ) -> Result<Self, AssetProcessingError> {
        let size = settings.size.pixels_per_em();
        let units_per_em = f32::from(content.units_per_em());
        let drafts = drafts(content, &settings.zones, units_per_em)?;
        let boxes: Vec<(u32, [f32; 4])> = drafts
            .iter()
            .map(|draft| (draft.codepoint, draft.bounds))
            .collect();
        let geometry = FieldGeometry::derive(&boxes, units_per_em, size)?;
        let rects: Vec<atlas::Rect> = drafts
            .iter()
            .map(|draft| atlas::Rect {
                codepoint: draft.codepoint,
                w: geometry.width(draft.bounds) as u16,
                h: geometry.height(draft.bounds) as u16,
            })
            .collect();
        let placements = atlas::place(&rects)?;
        let layers = atlas::layers(&placements);
        let codepoint_of: BTreeMap<u16, u32> = drafts
            .iter()
            .map(|draft| (draft.glyph_id, draft.codepoint))
            .collect();
        let items = plan_items(&placements, drafts, &geometry);
        let metrics = metrics(content, units_per_em, geometry.field_range_em());
        let kern = build_kern(content, &codepoint_of, units_per_em);
        Ok(Self {
            geometry,
            correct_error,
            layers,
            items,
            metrics,
            kern,
        })
    }

    /// Builds the Font Asset of this plan with the Asset Ref of the atlas.
    pub(super) fn into_asset(self, atlas: AssetRef<ImageAsset>) -> FontAsset {
        let glyphs: Vec<Glyph> = self.items.into_iter().map(|item| item.glyph).collect();
        FontAsset::new(self.metrics, atlas, glyphs, self.kern)
    }
}

/// Returns the draft of every Glyph that the Zones cover: the codepoints of a
/// Zone that the font draws at least one outline for, each with an outline.
///
/// A Zone that yields no Glyph is dropped with a warning.
fn drafts(
    content: &FontContent,
    zones: &BTreeMap<String, Option<String>>,
    units_per_em: f32,
) -> Result<Vec<Draft>, AssetProcessingError> {
    let mut codepoints = BTreeSet::new();
    for (name, zone) in resolve_zones(zones)? {
        if zone
            .iter()
            .any(|&codepoint| outlined(content, codepoint).is_some())
        {
            codepoints.extend(zone);
        } else {
            log::warn!("the Zone {name} yields no Glyph and is dropped");
        }
    }
    let drafts: Vec<Draft> = codepoints
        .into_iter()
        .filter_map(|codepoint| draft(content, codepoint, units_per_em))
        .collect();
    if drafts.is_empty() {
        log::error!("the zones of the font processor hold no glyph of the font");
        return Err(AssetProcessingError::Empty);
    }
    Ok(drafts)
}

/// Returns the glyph id and the outline that `codepoint` draws, or `None` when
/// the font draws no outline for it.
fn outlined(content: &FontContent, codepoint: u32) -> Option<(u16, &Outline)> {
    let glyph_id = content.glyph_id(codepoint)?;
    Some((glyph_id, content.outline(glyph_id)?))
}

/// Returns the draft of `codepoint` from its font outline, or `None` when the
/// font draws no outline for it.
fn draft(content: &FontContent, codepoint: u32, units_per_em: f32) -> Option<Draft> {
    let (glyph_id, outline) = outlined(content, codepoint)?;
    let advance = content
        .advance(glyph_id)
        .map_or(0.0, |advance| f32::from(advance) / units_per_em);
    Some(Draft {
        codepoint,
        glyph_id,
        advance,
        bounds: outline.bounds(),
        contours: outline.contours().to_vec(),
    })
}

/// Joins the placements with the drafts of their Glyphs.
fn plan_items(
    placements: &[atlas::Placement],
    drafts: Vec<Draft>,
    geometry: &FieldGeometry,
) -> Vec<PlanItem> {
    let mut items = Vec::with_capacity(placements.len());
    for (placement, draft) in placements.iter().zip(drafts) {
        items.push(PlanItem {
            glyph: Glyph {
                codepoint: draft.codepoint,
                advance: draft.advance,
                plane_bounds: geometry.plane_bounds(draft.bounds, placement.w, placement.h),
                layer: placement.layer as u16,
                x: placement.x,
                y: placement.y,
                w: placement.w,
                h: placement.h,
            },
            bounds: draft.bounds,
            contours: draft.contours,
        });
    }
    items
}

/// Returns the metrics of the Font Asset for a field range of `field_range_em`.
fn metrics(content: &FontContent, units_per_em: f32, field_range_em: f32) -> Metrics {
    let units = |value: i16| f32::from(value) / units_per_em;
    let space_advance = content
        .glyph_id(u32::from(' '))
        .and_then(|glyph| content.advance(glyph))
        .map_or(0.0, |advance| f32::from(advance) / units_per_em);
    Metrics {
        ascender: units(content.ascender()),
        descender: units(content.descender()),
        line_gap: units(content.line_gap()),
        space_advance,
        field_range_em,
    }
}

/// Bakes the field of every Glyph of the plan into its Atlas Page.
pub(super) fn bake(plan: &FontPlan) -> Vec<RgbaImage> {
    let mut pages = atlas::pages(plan.layers);
    for item in &plan.items {
        let field = field::glyph_field(
            &item.contours,
            plan.geometry.affine(item.bounds),
            f64::from(plan.geometry.range()),
            item.glyph.w,
            item.glyph.h,
            plan.correct_error,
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
fn build_kern(
    content: &FontContent,
    codepoint_of: &BTreeMap<u16, u32>,
    units_per_em: f32,
) -> Vec<KernPair> {
    let mut kern = Vec::new();
    for pair in content.kerning() {
        let (Some(&left), Some(&right)) =
            (codepoint_of.get(&pair.left), codepoint_of.get(&pair.right))
        else {
            continue;
        };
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
) -> Result<Vec<(ZoneName, BTreeSet<u32>)>, AssetProcessingError> {
    let mut resolved = Vec::with_capacity(zones.len());
    for (name, value) in zones {
        let text = value
            .as_deref()
            .ok_or_else(|| AssetProcessingError::ZoneMissing {
                zone: ZoneName::new(name.clone()),
            })?;
        let zone = ZoneName::new(name.clone());
        let (start, end) = parse_zone(text, &zone)?;
        resolved.push((zone, (start..=end).collect()));
    }
    Ok(resolved)
}

/// Parses one zone range text into the included codepoint bounds.
fn parse_zone(text: &str, zone: &ZoneName) -> Result<(u32, u32), AssetProcessingError> {
    let invalid = || AssetProcessingError::ZoneRange {
        zone: zone.clone(),
        text: text.to_owned(),
    };
    let parse_one = |part: &str| -> Option<u32> {
        let hex = part.trim().strip_prefix("U+")?;
        u32::from_str_radix(hex, 16).ok()
    };
    let (start, end) = match text.trim().split_once("..") {
        Some((start, end)) => (
            parse_one(start).ok_or_else(invalid)?,
            parse_one(end).ok_or_else(invalid)?,
        ),
        None => {
            let point = parse_one(text.trim()).ok_or_else(invalid)?;
            (point, point)
        }
    };
    if start > end {
        return Err(invalid());
    }
    Ok((start, end))
}
