// SPDX-License-Identifier: GPL-3.0-or-later

//! Font Content: the parsed tables of one font file.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fdsm::bezier::{Point, Segment};
use fdsm::shape::Contour;
use ttf_parser::{Face, GlyphId, OutlineBuilder};
use vfs::{Vfs, VfsPath};

use crate::AssetImportError;
use crate::cook::extension_of;

use super::{Content, ContentImporter, Reads};

/// The largest number of mapped glyphs whose kerning pairs the importer reads.
///
/// The pair enumeration of GPOS pair adjustment and of the kern table is
/// quadratic over the mapped glyphs, so a font with a huge cmap costs the full
/// scan on every import. A font that maps more glyphs than this limit carries
/// no kerning pairs: its kerning slice is empty.
const KERNING_GLYPH_LIMIT: usize = 5000;

/// The outline of one glyph: its contours and its box, in font design units.
///
/// The contours are the fdsm shape of the glyph, so a Distance Field
/// rasteriser reads them without a conversion of its own.
#[derive(Debug, Clone)]
pub struct Outline {
    /// The contours of the glyph as fdsm segments.
    contours: Vec<Contour>,
    /// Bounding box as left, bottom, right, top in font design units.
    bounds: [f32; 4],
}

impl Outline {
    /// Returns the contours of the outline.
    #[must_use]
    pub fn contours(&self) -> &[Contour] {
        &self.contours
    }

    /// Returns the bounding box of the outline as left, bottom, right, top in
    /// font design units.
    #[must_use]
    pub fn bounds(&self) -> [f32; 4] {
        self.bounds
    }
}

/// One kerning pair of the source font, in glyph ids and font design units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KerningPair {
    /// The glyph id of the left glyph of the pair.
    pub left: u16,
    /// The glyph id of the right glyph of the pair.
    pub right: u16,
    /// The advance adjustment of the pair in font design units.
    pub value: i16,
}

/// The parsed tables of one font file: metrics, the codepoint to glyph map, the
/// advances, the outlines and the kerning pairs.
///
/// The content carries no distance field and no atlas, so one Font Content
/// value serves every size and every Zone.
#[derive(Debug, Clone)]
pub struct FontContent {
    units_per_em: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
    codepoints: BTreeMap<u32, u16>,
    advances: Vec<u16>,
    outlines: Vec<Option<Outline>>,
    kerning: Vec<KerningPair>,
}

impl FontContent {
    /// Returns the number of font design units per em.
    #[must_use]
    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    /// Returns the ascender in font design units.
    #[must_use]
    pub fn ascender(&self) -> i16 {
        self.ascender
    }

    /// Returns the descender in font design units, negative below the baseline.
    #[must_use]
    pub fn descender(&self) -> i16 {
        self.descender
    }

    /// Returns the line gap in font design units.
    #[must_use]
    pub fn line_gap(&self) -> i16 {
        self.line_gap
    }

    /// Returns the glyph id that codepoint maps to, or None when the font maps no
    /// glyph for it.
    #[must_use]
    pub fn glyph_id(&self, codepoint: u32) -> Option<u16> {
        self.codepoints.get(&codepoint).copied()
    }

    /// Returns the horizontal advance of glyph in font design units.
    #[must_use]
    pub fn advance(&self, glyph: u16) -> Option<u16> {
        self.advances.get(usize::from(glyph)).copied()
    }

    /// Returns the outline of glyph, or None when the glyph has no contour.
    #[must_use]
    pub fn outline(&self, glyph: u16) -> Option<&Outline> {
        self.outlines.get(usize::from(glyph))?.as_ref()
    }

    /// Returns the kerning pairs of the font, sorted by glyph ids.
    #[must_use]
    pub fn kerning(&self) -> &[KerningPair] {
        &self.kerning
    }
}

impl Content for FontContent {}

/// Loads Font Content from a .ttf or .otf font file through a Vfs.
pub struct FontImporter<'vfs> {
    vfs: &'vfs Vfs,
}

impl fmt::Debug for FontImporter<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FontImporter")
            .finish_non_exhaustive()
    }
}

impl<'vfs> FontImporter<'vfs> {
    /// Creates an importer that reads through vfs.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs) -> Self {
        Self { vfs }
    }
}

impl ContentImporter<FontContent> for FontImporter<'_> {
    fn import(&self, source: &VfsPath, reads: &Reads) -> Result<FontContent, AssetImportError> {
        if !has_font_extension(source) {
            log::error!("the font source {source} has an extension other than .ttf or .otf");
            return Err(AssetImportError::UnsupportedExtension {
                path: source.clone(),
            });
        }
        let bytes = self.vfs.load(source)?;
        reads.record(source);
        parse(&bytes)
    }
}

/// Returns whether path names a file with a .ttf or .otf extension.
fn has_font_extension(path: &VfsPath) -> bool {
    extension_of(path).is_some_and(|extension| {
        extension.eq_ignore_ascii_case("ttf") || extension.eq_ignore_ascii_case("otf")
    })
}

/// Collects the contours of one glyph as fdsm segments, in font design units.
struct Builder {
    contours: Vec<Contour>,
    segments: Vec<Segment>,
    start: Point,
    last: Point,
}

impl Default for Builder {
    fn default() -> Self {
        Self {
            contours: Vec::new(),
            segments: Vec::new(),
            start: Point::origin(),
            last: Point::origin(),
        }
    }
}

impl Builder {
    /// Pushes a segment unless its two ends coincide, because the generator
    /// divides by a zero segment length.
    fn push(&mut self, segment: Segment) {
        if segment.start() != segment.end() {
            self.segments.push(segment);
        }
    }

    /// Returns the contours collected so far, and closes a contour that has no
    /// Close command.
    fn finish(mut self) -> Vec<Contour> {
        if !self.segments.is_empty() {
            self.contours.push(Contour {
                segments: std::mem::take(&mut self.segments),
            });
        }
        self.contours
    }
}

impl OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = Point::new(f64::from(x), f64::from(y));
        self.last = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let point = Point::new(f64::from(x), f64::from(y));
        let segment = Segment::line(self.last, point);
        self.push(segment);
        self.last = point;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let control = Point::new(f64::from(x1), f64::from(y1));
        let point = Point::new(f64::from(x), f64::from(y));
        let segment = Segment::quad(self.last, control, point);
        self.push(segment);
        self.last = point;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let first = Point::new(f64::from(x1), f64::from(y1));
        let second = Point::new(f64::from(x2), f64::from(y2));
        let point = Point::new(f64::from(x), f64::from(y));
        let segment = Segment::cubic(self.last, first, second, point);
        self.push(segment);
        self.last = point;
    }

    fn close(&mut self) {
        if self.last != self.start {
            let segment = Segment::line(self.last, self.start);
            self.push(segment);
        }
        self.contours.push(Contour {
            segments: std::mem::take(&mut self.segments),
        });
        self.last = self.start;
    }
}

/// Parses the font bytes into owned content.
fn parse(bytes: &[u8]) -> Result<FontContent, AssetImportError> {
    let face = Face::parse(bytes, 0).map_err(|error| {
        log::error!("font bytes do not parse: {error}");
        AssetImportError::Unreadable
    })?;
    let units_per_em = face.units_per_em();
    let glyph_count = usize::from(face.number_of_glyphs());

    let mut codepoints: BTreeMap<u32, u16> = BTreeMap::new();
    if let Some(cmap) = face.tables().cmap {
        for subtable in cmap.subtables {
            if !subtable.is_unicode() {
                continue;
            }
            subtable.codepoints(|codepoint| {
                if codepoints.contains_key(&codepoint) {
                    return;
                }
                if let Some(id) = subtable.glyph_index(codepoint) {
                    codepoints.insert(codepoint, id.0);
                }
            });
        }
    }

    let mut advances = vec![0u16; glyph_count];
    let mut outlines: Vec<Option<Outline>> = Vec::with_capacity(glyph_count);
    for (index, advance_slot) in advances.iter_mut().enumerate() {
        let glyph = GlyphId(u16::try_from(index).expect("a glyph count fits in u16"));
        if let Some(advance) = face.glyph_hor_advance(glyph) {
            *advance_slot = advance;
        }
        let mut builder = Builder::default();
        let bounds = face.outline_glyph(glyph, &mut builder).map(|rect| {
            [
                f32::from(rect.x_min),
                f32::from(rect.y_min),
                f32::from(rect.x_max),
                f32::from(rect.y_max),
            ]
        });
        outlines.push(bounds.map(|bounds| Outline {
            contours: builder.finish(),
            bounds,
        }));
    }

    let kerning = extract_kerning(&face, &codepoints);
    let [ascender, descender, line_gap] = vertical_metrics(&face);

    Ok(FontContent {
        units_per_em,
        ascender,
        descender,
        line_gap,
        codepoints,
        advances,
        outlines,
        kerning,
    })
}

/// Returns the ascender, the descender and the line gap of face in font design units.
///
/// The OS/2 typographic values apply when the font sets the USE_TYPO_METRICS bit,
/// and the hhea values apply otherwise.
fn vertical_metrics(face: &Face<'_>) -> [i16; 3] {
    if let Some(os_2) = face.tables().os2
        && os_2.use_typographic_metrics()
    {
        return [
            os_2.typographic_ascender(),
            os_2.typographic_descender(),
            os_2.typographic_line_gap(),
        ];
    }
    let hhea = face.tables().hhea;
    [hhea.ascender, hhea.descender, hhea.line_gap]
}

/// Returns the kerning pairs of face whose two glyphs codepoints maps.
///
/// The pairs come from GPOS pair adjustment when the font has a kern feature,
/// and from the kern table otherwise. A font that maps more than
/// [`KERNING_GLYPH_LIMIT`] glyphs gets no pairs.
fn extract_kerning(face: &Face<'_>, codepoints: &BTreeMap<u32, u16>) -> Vec<KerningPair> {
    let mapped: BTreeSet<u16> = codepoints.values().copied().collect();
    if mapped.len() > KERNING_GLYPH_LIMIT {
        return Vec::new();
    }
    let mut pairs: BTreeMap<(u16, u16), i32> = BTreeMap::new();
    if !extract_gpos(face, &mapped, &mut pairs) {
        extract_kern(face, &mapped, &mut pairs);
    }
    pairs
        .into_iter()
        .filter_map(|((left, right), value)| {
            let value = i16::try_from(value).ok()?;
            (value != 0).then_some(KerningPair { left, right, value })
        })
        .collect()
}

/// Reads the GPOS pair adjustment pairs of the kern feature into pairs, and
/// returns whether the font holds such a feature with a pair adjustment lookup.
fn extract_gpos(
    face: &Face<'_>,
    mapped: &BTreeSet<u16>,
    pairs: &mut BTreeMap<(u16, u16), i32>,
) -> bool {
    use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};

    let Some(gpos) = face.tables().gpos else {
        return false;
    };
    let Some(feature) = gpos.features.find(ttf_parser::Tag::from_bytes(b"kern")) else {
        return false;
    };
    let mut found = false;
    for index in feature.lookup_indices {
        let Some(lookup) = gpos.lookups.get(index) else {
            continue;
        };
        for subtable in 0..lookup.subtables.len() {
            let Some(PositioningSubtable::Pair(pair)) =
                lookup.subtables.get::<PositioningSubtable>(subtable)
            else {
                continue;
            };
            found = true;
            match pair {
                PairAdjustment::Format1 { coverage, sets } => {
                    for &left in mapped {
                        let Some(set_index) = coverage.get(GlyphId(left)) else {
                            continue;
                        };
                        let Some(set) = sets.get(set_index) else {
                            continue;
                        };
                        for &right in mapped {
                            if let Some((value, _)) = set.get(GlyphId(right)) {
                                add_pair(pairs, left, right, i32::from(value.x_advance));
                            }
                        }
                    }
                }
                PairAdjustment::Format2 {
                    coverage,
                    classes,
                    matrix,
                } => {
                    for &left in mapped {
                        if coverage.get(GlyphId(left)).is_none() {
                            continue;
                        }
                        let left_class = classes.0.get(GlyphId(left));
                        for &right in mapped {
                            let right_class = classes.1.get(GlyphId(right));
                            if let Some((value, _)) = matrix.get((left_class, right_class)) {
                                add_pair(pairs, left, right, i32::from(value.x_advance));
                            }
                        }
                    }
                }
            }
        }
    }
    found
}

/// Reads the pairs of the kern table into pairs.
fn extract_kern(face: &Face<'_>, mapped: &BTreeSet<u16>, pairs: &mut BTreeMap<(u16, u16), i32>) {
    let Some(kern) = face.tables().kern else {
        return;
    };
    for subtable in kern.subtables {
        if !subtable.horizontal {
            continue;
        }
        match &subtable.format {
            ttf_parser::kern::Format::Format0(format0) => {
                for pair in format0.pairs {
                    let left = pair.left().0;
                    let right = pair.right().0;
                    if mapped.contains(&left) && mapped.contains(&right) {
                        add_pair(pairs, left, right, i32::from(pair.value));
                    }
                }
            }
            _ => {
                for &left in mapped {
                    for &right in mapped {
                        if let Some(value) = subtable.glyphs_kerning(GlyphId(left), GlyphId(right))
                        {
                            add_pair(pairs, left, right, i32::from(value));
                        }
                    }
                }
            }
        }
    }
}

/// Adds value to the pair left, right of pairs.
fn add_pair(pairs: &mut BTreeMap<(u16, u16), i32>, left: u16, right: u16, value: i32) {
    if value != 0 {
        *pairs.entry((left, right)).or_default() += value;
    }
}
