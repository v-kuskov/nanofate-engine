// SPDX-License-Identifier: GPL-3.0-or-later

//! The Distance Field rasteriser: turns the outline of one Glyph into the RGBA8
//! field rect of the atlas, and copies a rect into an atlas page.

use fdsm::{
    bezier::scanline::FillRule,
    correct_error::{ErrorCorrectionConfig, correct_error_mtsdf},
    generate::generate_mtsdf,
    render::correct_sign_mtsdf,
    shape::{Contour, Shape},
    transform::Transform,
};
use image::{ImageBuffer, Rgba, RgbaImage};
use nalgebra::Affine2;

/// The edge colouring threshold, in radians of the sine of the corner angle,
/// that msdf-atlas-gen uses by default.
const EDGE_COLOR_THRESHOLD: f64 = 0.03;

/// The edge colouring seed, as msdf-atlas-gen uses by default.
const EDGE_COLOR_SEED: u64 = 69_441_337_420;

/// Builds the Distance Field of one Glyph in the texel space of its field rect.
///
/// `contours` are the contours of the Glyph in font design units. `affine`
/// maps the outline from font design units into the texel coordinates of the
/// rect, with y flipped so that row 0 is the top of the rect. `range` is the
/// Distance Range in texels. When `correct_error` is true, the bake runs the
/// error correction of fdsm before the sign correction.
///
/// The result is a rect of `width` by `height` RGBA8 texels: the three MSDF
/// channels and the true SDF channel. Each channel maps 0.0 through 1.0 to 0
/// through 255.
pub(super) fn glyph_field(
    contours: &[Contour],
    affine: Affine2<f64>,
    range: f64,
    width: u16,
    height: u16,
    correct_error: bool,
) -> RgbaImage {
    let mut shape = Shape::<Contour> {
        contours: contours.to_vec(),
    };
    shape.transform(&affine);
    let colored = Shape::edge_coloring_simple(shape, EDGE_COLOR_THRESHOLD, EDGE_COLOR_SEED);
    let prepared = colored.prepare();
    let mut field: ImageBuffer<Rgba<f32>, Vec<f32>> =
        ImageBuffer::new(u32::from(width), u32::from(height));
    generate_mtsdf(&prepared, range, &mut field);
    if correct_error {
        correct_error_mtsdf(
            &mut field,
            &colored,
            &prepared,
            range,
            &ErrorCorrectionConfig::default(),
        );
    }
    correct_sign_mtsdf(&mut field, &prepared, FillRule::Nonzero);
    let mut image = RgbaImage::new(u32::from(width), u32::from(height));
    for (column, row, texel) in field.enumerate_pixels() {
        let channel = |value: f32| ((value * 255.0).round()).clamp(0.0, 255.0) as u8;
        let [red, green, blue, alpha] = texel.0;
        image.put_pixel(
            column,
            row,
            Rgba([channel(red), channel(green), channel(blue), channel(alpha)]),
        );
    }
    image
}

/// Copies the field of one Glyph into its atlas page at x, y.
pub(super) fn blit(page: &mut RgbaImage, field: &RgbaImage, x: u16, y: u16) {
    image::imageops::replace(page, field, i64::from(x), i64::from(y));
}
