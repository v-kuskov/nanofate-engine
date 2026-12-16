// SPDX-License-Identifier: GPL-3.0-or-later

//! The Font Asset payload: the metrics, the glyph table, the block lookup
//! index, the kerning table and the Asset Ref to the atlas Image Asset.

use speedy::{Readable, Writable};
use uuid::uuid;

use crate::{Asset, AssetRef, Compression, ImageAsset};

/// One Glyph of a Font Asset: its codepoint, its advance, the field box and the
/// field rect on its atlas page.
#[derive(Debug, Clone, Copy, PartialEq, Readable, Writable)]
pub struct Glyph {
    /// The Unicode codepoint that the Glyph draws and the sort key of the glyph
    /// table. It is at most U+10FFFF.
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

/// The metrics of a Font Asset: the vertical metrics, the space advance and
/// the Distance Range in em units.
///
/// The fields serialize inline in this order, so the record adds no framing to
/// a payload.
#[derive(Debug, Clone, Copy, PartialEq, Readable, Writable)]
pub struct Metrics {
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
}

/// The cooked Font Asset payload.
///
/// The header carries the [`Metrics`] record, beside the Asset Ref to the Image
/// Asset whose array layers are the atlas pages, the block lookup index, the
/// glyph table sorted by codepoint, and the kerning table sorted by codepoint
/// pair. [`FontAsset::new`] establishes this order.
#[derive(Debug, Clone, PartialEq, Readable, Writable)]
pub struct FontAsset {
    /// The vertical metrics, the space advance and the Distance Range in em
    /// units.
    metrics: Metrics,
    /// The Image Asset whose array layers are the atlas pages.
    atlas: AssetRef<ImageAsset>,
    /// Block lookup index: one entry per 64 codepoints through the highest
    /// cooked codepoint, plus a sentinel equal to `glyphs.len()`.
    blocks: Vec<u32>,
    /// Glyphs sorted by codepoint.
    glyphs: Vec<Glyph>,
    /// Kerning pairs sorted by `(left, right)` codepoint.
    kern: Vec<KernPair>,
}

impl Asset for FontAsset {
    const TYPE: uuid::Uuid = uuid!("8f2ec0e3-363e-41d8-a4f1-6f984f1be7b3");

    const VERSION: u32 = 1;

    // The glyph table compresses well with the zstd level of the Image Asset.
    const COMPRESSION: Compression = Compression::Zstd { level: 20 };
}

impl FontAsset {
    /// The number of bits that one block of the lookup index covers: one
    /// entry per 64 codepoints.
    pub const BLOCK_SHIFT: u32 = 6;

    /// The highest Unicode codepoint of the lookup index.
    const MAX_CODEPOINT: u32 = 0x10FFFF;

    /// Returns a Font Asset that holds `metrics`, the atlas `atlas`, the Glyphs
    /// `glyphs` and the kerning pairs `kern`.
    ///
    /// The constructor establishes the ordering invariants of the payload: it
    /// sorts the Glyphs by codepoint, keeps the first of two Glyphs that share
    /// a codepoint, derives the block lookup index from the sorted Glyphs, and
    /// sorts the kerning pairs by `(left, right)`.
    ///
    /// A Glyph codepoint is a Unicode codepoint and it is at most U+10FFFF. A
    /// Glyph whose codepoint lies above that bound stays in the table but the
    /// block lookup reaches no Glyph above U+10FFFF.
    #[must_use]
    pub fn new(
        metrics: Metrics,
        atlas: AssetRef<ImageAsset>,
        glyphs: Vec<Glyph>,
        kern: Vec<KernPair>,
    ) -> Self {
        let mut glyphs = glyphs;
        glyphs.sort_by_key(|glyph| glyph.codepoint);
        glyphs.dedup_by_key(|glyph| glyph.codepoint);
        let blocks = Self::build_blocks(&glyphs);
        let mut kern = kern;
        kern.sort_by_key(|pair| (pair.left, pair.right));
        Self {
            metrics,
            atlas,
            blocks,
            glyphs,
            kern,
        }
    }

    /// Returns the block lookup index of `glyphs`, which must be sorted by
    /// codepoint.
    ///
    /// The index holds one entry per 64 codepoints from 0 through the highest
    /// codepoint, plus a sentinel equal to the number of Glyphs through that
    /// codepoint. `blocks[b]` is the index of the first Glyph whose codepoint
    /// is at or above `b << BLOCK_SHIFT`. No Glyph gives an empty Vec.
    ///
    /// The highest codepoint counts at most as U+10FFFF, so a Glyph whose
    /// codepoint lies above that bound costs no block and stays outside the
    /// lookup.
    fn build_blocks(glyphs: &[Glyph]) -> Vec<u32> {
        let Some(last) = glyphs.last() else {
            return Vec::new();
        };
        let highest = last.codepoint.min(Self::MAX_CODEPOINT);
        let block_count = (highest >> Self::BLOCK_SHIFT) as usize + 1;
        let mut blocks = Vec::with_capacity(block_count + 1);
        let mut index = 0usize;
        for block in 0..block_count {
            let start = (block as u32) << Self::BLOCK_SHIFT;
            while index < glyphs.len() && glyphs[index].codepoint < start {
                index += 1;
            }
            blocks.push(index as u32);
        }
        let reachable = glyphs
            .iter()
            .take_while(|glyph| glyph.codepoint <= highest)
            .count();
        blocks.push(reachable as u32);
        blocks
    }

    /// Returns the metrics of this Font Asset.
    #[must_use]
    pub fn metrics(&self) -> Metrics {
        self.metrics
    }

    /// Returns the Asset Ref to the atlas Image Asset.
    #[must_use]
    pub fn atlas(&self) -> AssetRef<ImageAsset> {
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
