// SPDX-License-Identifier: GPL-3.0-or-later

//! The field geometry of one Glyph: the Distance Range, the field rect rule
//! and the affine of the field.

use nalgebra::{Affine2, Matrix3};

use crate::AssetProcessingError;

/// The largest extent of the field cell of one Glyph, in texels.
const CELL_CAP: f32 = 48.0;

/// The smallest Distance Range, in texels, that keeps the field sharp.
const MIN_RANGE: u32 = 2;

/// The field geometry of one Glyph: the cooked em, Distance Range in texels,
/// the em fraction of that range and the field box rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FieldGeometry {
    em: f32,
    size: f32,
    range: u32,
    field_range_em: f32,
}

impl FieldGeometry {
    /// Derives the Distance Range from the worst glyph box and the size.
    ///
    /// `boxes` holds `(codepoint, bounds)` with `bounds` as
    /// `[left, bottom, right, top]` in font design units.
    pub(crate) fn derive(
        boxes: &[(u32, [f32; 4])],
        units_per_em: f32,
        size: u32,
    ) -> Result<Self, AssetProcessingError> {
        let mut worst = 0.0f32;
        let mut worst_codepoint = 0u32;
        for &(codepoint, bounds) in boxes {
            let width = (bounds[2] - bounds[0]) / units_per_em;
            let height = (bounds[3] - bounds[1]) / units_per_em;
            let extent = width.max(height);
            if extent > worst {
                worst = extent;
                worst_codepoint = codepoint;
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
        let range = range as u32;
        Ok(Self {
            em: units_per_em,
            size: size as f32,
            range,
            field_range_em: range as f32 / size as f32,
        })
    }

    /// Returns the field rect width of a Glyph with `bounds`, in texels.
    pub(crate) fn width(&self, bounds: [f32; 4]) -> u32 {
        self.extent(bounds[2] - bounds[0])
    }

    /// Returns the field rect height of a Glyph with `bounds`, in texels.
    pub(crate) fn height(&self, bounds: [f32; 4]) -> u32 {
        self.extent(bounds[3] - bounds[1])
    }

    /// Returns the extent of `font_units` in texels, widened by the Distance
    /// Range on both sides and at least one texel.
    fn extent(&self, font_units: f32) -> u32 {
        let texels = (font_units / self.em * self.size).ceil() as u32;
        (texels + self.range * 2).max(1)
    }

    /// Returns the plane bounds of a Glyph with `bounds` and field rect of
    /// `width` by `height` texels, as `[left, top, right, bottom]` in em with
    /// y up.
    pub(crate) fn plane_bounds(&self, bounds: [f32; 4], width: u16, height: u16) -> [f32; 4] {
        let left = (bounds[0] / self.em) - self.field_range_em;
        let top = (bounds[3] / self.em) + self.field_range_em;
        let right = left + width as f32 / self.size;
        let bottom = top - height as f32 / self.size;
        [left, top, right, bottom]
    }

    /// Returns the affine from font units to the texel space of the field
    /// rect, with y flipped so that row 0 is the top of the rect.
    pub(crate) fn affine(&self, bounds: [f32; 4]) -> Affine2<f64> {
        let scale = f64::from(self.size / self.em);
        let range = f64::from(self.range);
        let translate_x = range - f64::from(bounds[0]) * scale;
        let translate_y = range + f64::from(bounds[3]) * scale;
        Affine2::from_matrix_unchecked(Matrix3::new(
            scale,
            0.0,
            translate_x,
            0.0,
            -scale,
            translate_y,
            0.0,
            0.0,
            1.0,
        ))
    }

    /// Returns the Distance Range in texels.
    pub(crate) fn range(&self) -> u32 {
        self.range
    }

    /// Returns the Distance Range as an em fraction.
    pub(crate) fn field_range_em(&self) -> f32 {
        self.field_range_em
    }
}

#[cfg(test)]
mod tests {
    use nalgebra::Point2;

    use super::FieldGeometry;
    use crate::AssetProcessingError;

    /// A glyph box of 0.25 by 0.5 em at the origin of a 1000 unit em.
    const BOX: [f32; 4] = [0.0, 0.0, 250.0, 500.0];

    #[test]
    fn the_distance_range_reaches_the_two_texel_minimum_at_the_cell_boundary() {
        let boxes = [(0x41, [-500.0, 0.0, 2250.0, 1000.0])];
        let geometry = FieldGeometry::derive(&boxes, 1000.0, 16)
            .expect("a 2.75 em box fits the 48 texel cell at size 16");
        assert_eq!(geometry.range(), 2, "a 2.75 em box leaves 4 texels");
        assert_eq!(
            geometry.field_range_em(),
            0.125,
            "two texels at sixteen pixels per em is one eighth of an em"
        );
    }

    #[test]
    fn a_box_that_does_not_fit_the_cell_gives_a_distance_range_error() {
        let boxes = [(0x41, BOX), (0x42, [0.0, 0.0, 3000.0, 1000.0])];
        let result = FieldGeometry::derive(&boxes, 1000.0, 16);
        assert!(
            matches!(
                result,
                Err(AssetProcessingError::DistanceRange {
                    codepoint: 0x42,
                    size: 16
                })
            ),
            "the widest box names the Glyph that does not fit the cell"
        );
    }

    #[test]
    fn the_field_rect_matches_the_extent_of_the_plane_bounds() {
        let boxes = [(0x41, BOX)];
        let geometry = FieldGeometry::derive(&boxes, 1000.0, 16)
            .expect("a 0.5 em box fits the 48 texel cell at size 16");
        let width = geometry.width(BOX);
        let height = geometry.height(BOX);
        assert_eq!(width, 44, "a 0.25 em box spans 4 texels and 2 ranges of 20");
        assert_eq!(height, 48, "a 0.5 em box spans 8 texels and 2 ranges of 20");
        let [left, top, right, bottom] = geometry.plane_bounds(BOX, width as u16, height as u16);
        assert!(
            ((right - left) - width as f32 / 16.0).abs() < 1e-6,
            "the plane bounds width is the field rect width in em"
        );
        assert!(
            ((top - bottom) - height as f32 / 16.0).abs() < 1e-6,
            "the plane bounds height is the field rect height in em"
        );
    }

    #[test]
    fn the_affine_maps_the_glyph_box_to_the_range_offset_and_flips_y() {
        let boxes = [(0x41, BOX)];
        let geometry = FieldGeometry::derive(&boxes, 1000.0, 16)
            .expect("a 0.5 em box fits the 48 texel cell at size 16");
        let range = f64::from(geometry.range());
        let affine = geometry.affine(BOX);
        let corner = affine * Point2::new(f64::from(BOX[0]), f64::from(BOX[3]));
        assert!(
            (corner.x - range).abs() < 1e-9 && (corner.y - range).abs() < 1e-9,
            "the top left corner of the glyph box sits at the range offset"
        );
        let above = affine * Point2::new(f64::from(BOX[0]), f64::from(BOX[3]) + 100.0);
        assert!(
            above.y < range,
            "a point above the glyph box maps to a smaller texel y"
        );
        let right = affine * Point2::new(f64::from(BOX[2]), f64::from(BOX[3]));
        assert!(
            right.x > range,
            "a point to the right of the glyph box maps to a larger texel x"
        );
    }
}
