// SPDX-License-Identifier: GPL-3.0-or-later

//! The Font Asset payload: the metrics, the glyph table, the block lookup
//! index, the kerning table and the Asset Ref to the atlas Image Asset.

use speedy::{Readable, Writable};
use uuid::uuid;

use crate::{Asset, AssetRef, Compression};

/// One Glyph of a Font Asset: its codepoint, its advance, the field box and the
/// field rect on its atlas page.
#[derive(Debug, Clone, Copy, PartialEq, Readable, Writable)]
pub struct Glyph {
    /// The codepoint the Glyph draws and the sort key of the glyph table.
    pub codepoint: u32,
    /// Advance in em units.
    pub advance: f32,
    /// Field box in em units from the cursor origin, y up:
    /// `left, top, right, bottom`. It matches the field rect exactly.
    pub plane_bounds: [f32; 4],
    /// The atlas page (array layer) that holds the field rect.
    pub layer: u16,
    /// Field rect origin in page texels, x.
    pub x: u16,
    /// Field rect origin in page texels, y.
    pub y: u16,
    /// Field rect extent in page texels, width.
    pub w: u16,
    /// Field rect extent in page texels, height.
    pub h: u16,
}

/// One kerning pair of a Font Asset: the two codepoints and the advance
/// adjustment in em units.
#[derive(Debug, Clone, Copy, PartialEq, Readable, Writable)]
pub struct KernPair {
    /// The codepoint of the left glyph of the pair.
    pub left: u32,
    /// The codepoint of the right glyph of the pair.
    pub right: u32,
    /// Kerning adjustment in em units, added to the advance of the left glyph.
    pub value: f32,
}

/// The cooked Font Asset payload.
///
/// The header carries the vertical metrics, the space advance and the Distance
/// Range in em units, beside the Asset Ref to the Image Asset whose array
/// layers are the atlas pages, the block lookup index, the glyph table sorted
/// by codepoint, and the kerning table sorted by codepoint pair.
#[derive(Debug, Clone, PartialEq, Readable, Writable)]
pub struct FontAsset {
    /// Ascender in em units.
    pub ascender: f32,
    /// Descender in em units, negative below the baseline.
    pub descender: f32,
    /// Line gap in em units.
    pub line_gap: f32,
    /// Advance of U+0020 in em units.
    pub space_advance: f32,
    /// The Distance Range divided by the cooked em.
    pub field_range_em: f32,
    /// The Image Asset whose array layers are the atlas pages.
    pub atlas: AssetRef,
    /// Block lookup index: one entry per 64 codepoints through the highest
    /// cooked codepoint, plus a sentinel equal to `glyphs.len()`.
    pub blocks: Vec<u32>,
    /// Glyphs sorted by codepoint.
    pub glyphs: Vec<Glyph>,
    /// Kerning pairs sorted by `(left, right)` codepoint.
    pub kern: Vec<KernPair>,
}

impl FontAsset {
    /// The number of bits that one block of the lookup index covers: one
    /// entry per 64 codepoints.
    pub const BLOCK_SHIFT: u32 = 6;
}

impl Asset for FontAsset {
    const TYPE: uuid::Uuid = uuid!("8f2ec0e3-363e-41d8-a4f1-6f984f1be7b3");

    const VERSION: u32 = 1;

    // The glyph table compresses well with the zstd level of the Image Asset.
    const COMPRESSION: Compression = Compression::Zstd { level: 20 };
}

impl FontAsset {
    /// Returns the ascender in em units.
    #[must_use]
    pub fn ascender(&self) -> f32 {
        self.ascender
    }

    /// Returns the descender in em units.
    #[must_use]
    pub fn descender(&self) -> f32 {
        self.descender
    }

    /// Returns the line gap in em units.
    #[must_use]
    pub fn line_gap(&self) -> f32 {
        self.line_gap
    }

    /// Returns the advance of U+0020 in em units.
    #[must_use]
    pub fn space_advance(&self) -> f32 {
        self.space_advance
    }

    /// Returns the Distance Range divided by the cooked em.
    #[must_use]
    pub fn field_range_em(&self) -> f32 {
        self.field_range_em
    }

    /// Returns the Asset Ref to the atlas Image Asset.
    #[must_use]
    pub fn atlas(&self) -> AssetRef {
        self.atlas
    }

    /// Returns the block lookup index.
    #[must_use]
    pub fn blocks(&self) -> &[u32] {
        &self.blocks
    }

    /// Returns the glyph table, sorted by codepoint.
    #[must_use]
    pub fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }

    /// Returns the kerning table, sorted by `(left, right)` codepoint.
    #[must_use]
    pub fn kern(&self) -> &[KernPair] {
        &self.kern
    }

    /// Returns the Glyph of `codepoint`, or `None` when the Font Asset has no
    /// Glyph for it.
    ///
    /// The lookup reads one entry of the block index and scans the glyphs of
    /// that block while their codepoint is below `codepoint`.
    #[must_use]
    pub fn glyph(&self, codepoint: u32) -> Option<&Glyph> {
        let block = (codepoint >> Self::BLOCK_SHIFT) as usize;
        if block + 1 >= self.blocks.len() {
            return None;
        }
        let start = self.blocks[block] as usize;
        for glyph in &self.glyphs[start..] {
            if glyph.codepoint == codepoint {
                return Some(glyph);
            }
            if glyph.codepoint > codepoint {
                return None;
            }
        }
        None
    }

    /// Returns the kerning value in em units of the pair `left`, `right`, or
    /// `None` when the kerning table holds no such pair.
    #[must_use]
    pub fn kern_value(&self, left: u32, right: u32) -> Option<f32> {
        self.kern
            .binary_search_by(|pair| (pair.left, pair.right).cmp(&(left, right)))
            .ok()
            .map(|index| self.kern[index].value)
    }
}
