// SPDX-License-Identifier: GPL-3.0-or-later

//! The Distance Field rasteriser: turns the outline of one Glyph into the RGBA8
//! field rect of the atlas, and copies a rect into an atlas page.

use fdsm::{
    bezier::{Point, Segment, scanline::FillRule},
    correct_error::{ErrorCorrectionConfig, correct_error_mtsdf},
    generate::generate_mtsdf,
    render::correct_sign_mtsdf,
    shape::{Contour, Shape},
    transform::Transform,
};
use image::{ImageBuffer, Rgba, RgbaImage};
use nalgebra::Affine2;

use crate::content::OutlineCommand;

/// The edge colouring threshold, in radians of the sine of the corner angle,
/// that msdf-atlas-gen uses by default.
const EDGE_COLOR_THRESHOLD: f64 = 0.03;

/// The edge colouring seed, as msdf-atlas-gen uses by default.
const EDGE_COLOR_SEED: u64 = 69_441_337_420;

/// Builds the Distance Field of one Glyph in the texel space of its field rect.
///
/// `affine` maps the outline of the Glyph from font design units into the
/// texel coordinates of the rect, with y flipped so that row 0 is the top of
/// the rect. `range` is the Distance Range in texels.
///
/// The result is a rect of `width` by `height` RGBA8 texels: the three MSDF
/// channels and the true SDF channel. Each channel maps 0.0 through 1.0 to 0
/// through 255.
pub(super) fn glyph_field(
    commands: &[OutlineCommand],
    affine: Affine2<f64>,
    range: f64,
    width: u16,
    height: u16,
) -> RgbaImage {
    let mut shape = Shape::<Contour> {
        contours: build_contours(commands),
    };
    shape.transform(&affine);
    let colored = Shape::edge_coloring_simple(shape, EDGE_COLOR_THRESHOLD, EDGE_COLOR_SEED);
    let prepared = colored.prepare();
    let mut field: ImageBuffer<Rgba<f32>, Vec<f32>> =
        ImageBuffer::new(u32::from(width), u32::from(height));
    generate_mtsdf(&prepared, range, &mut field);
    correct_error_mtsdf(
        &mut field,
        &colored,
        &prepared,
        range,
        &ErrorCorrectionConfig::default(),
    );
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

/// Builds the contours of a Glyph from the stored outline commands.
pub(super) fn build_contours(commands: &[OutlineCommand]) -> Vec<Contour> {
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

/// Copies the field of one Glyph into its atlas page at x, y.
pub(super) fn blit(page: &mut RgbaImage, field: &RgbaImage, x: u16, y: u16) {
    for row in 0..field.height() {
        for column in 0..field.width() {
            let texel = *field.get_pixel(column, row);
            page.put_pixel(u32::from(x) + column, u32::from(y) + row, texel);
        }
    }
}
