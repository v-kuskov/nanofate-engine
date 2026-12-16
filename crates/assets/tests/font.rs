// SPDX-License-Identifier: GPL-3.0-or-later

use assets::{Asset, AssetId, AssetRef, FontAsset, Glyph, ImageAsset, KernPair, Metrics};
use speedy::{Readable, Writable};

fn round_trip(asset: FontAsset) -> FontAsset {
    let payload = asset.write_to_vec().unwrap();
    FontAsset::read_from_buffer_copying_data(&payload).unwrap()
}

fn atlas_ref() -> AssetRef<ImageAsset> {
    AssetRef::new::<ImageAsset>(AssetId::of(&[b"font_atlas"]))
}

/// Returns a Font Asset with glyphs in two blocks: U+0041 and U+0042 share block
/// 1, and U+0100 opens block 4.
fn sample() -> FontAsset {
    FontAsset::new(
        sample_metrics(),
        atlas_ref(),
        vec![
            Glyph {
                codepoint: 0x41,
                advance: 0.6323242,
                plane_bounds: [-0.28125, 0.9980469, 0.9375, -0.28320313],
                layer: 0,
                x: 261,
                y: 0,
                w: 39,
                h: 41,
            },
            Glyph {
                codepoint: 0x42,
                advance: 0.6459961,
                plane_bounds: [-0.18359375, 0.9951172, 0.87890625, -0.2861328],
                layer: 0,
                x: 302,
                y: 0,
                w: 34,
                h: 41,
            },
            Glyph {
                codepoint: 0x100,
                advance: 0.6,
                plane_bounds: [-0.1, 0.9, 0.5, -0.1],
                layer: 1,
                x: 0,
                y: 0,
                w: 30,
                h: 40,
            },
        ],
        vec![
            KernPair {
                left: 0x41,
                right: 0x56,
                value: -0.075,
            },
            KernPair {
                left: 0x42,
                right: 0x41,
                value: 0.03125,
            },
        ],
    )
}

/// Returns the metrics of the sample Font Asset.
fn sample_metrics() -> Metrics {
    Metrics {
        ascender: 1.0688477,
        descender: -0.29296875,
        line_gap: 0.0,
        space_advance: 0.25976563,
        field_range_em: 0.28125,
    }
}

/// Returns one Glyph with the codepoint `codepoint` and the given advance.
fn glyph(codepoint: u32, advance: f32) -> Glyph {
    Glyph {
        codepoint,
        advance,
        plane_bounds: [0.0, 0.0, 0.0, 0.0],
        layer: 0,
        x: 0,
        y: 0,
        w: 0,
        h: 0,
    }
}

#[test]
fn font_survives_its_payload() {
    let asset = sample();

    let loaded = round_trip(asset.clone());

    let metrics = loaded.metrics();
    assert_eq!(metrics.ascender, 1.0688477, "the ascender does not survive");
    assert_eq!(
        metrics.descender, -0.29296875,
        "the descender does not survive"
    );
    assert_eq!(metrics.line_gap, 0.0, "the line gap does not survive");
    assert_eq!(
        metrics.space_advance, 0.25976563,
        "the space advance does not survive"
    );
    assert_eq!(
        metrics.field_range_em, 0.28125,
        "the field range does not survive"
    );
    assert_eq!(
        loaded.atlas(),
        atlas_ref(),
        "the atlas ref does not survive"
    );
    assert_eq!(
        loaded.atlas().asset_type(),
        ImageAsset::TYPE,
        "the atlas ref does not name the Image Asset type"
    );
    assert_eq!(loaded.blocks(), asset.blocks(), "the blocks do not survive");
    assert_eq!(loaded.glyphs(), asset.glyphs(), "the glyphs do not survive");
    assert_eq!(loaded.kern(), asset.kern(), "the kerning does not survive");
    assert_eq!(loaded, asset, "the payload is not the asset it wrote");
}

#[test]
fn glyph_lookup_finds_a_glyph_and_reports_codepoints_it_lacks() {
    let asset = sample();

    assert_eq!(
        asset.glyph(0x41).map(|glyph| glyph.codepoint),
        Some(0x41),
        "a glyph of the first block is found"
    );
    assert_eq!(
        asset.glyph(0x42).map(|glyph| glyph.codepoint),
        Some(0x42),
        "the last glyph of the first block is found"
    );
    assert_eq!(
        asset
            .glyph(0x100)
            .map(|glyph| (glyph.codepoint, glyph.layer)),
        Some((0x100, 1)),
        "a glyph of another block is found with its layer"
    );
    assert_eq!(asset.glyph(0x00), None, "no glyph lies below U+0041");
    assert_eq!(
        asset.glyph(0x40),
        None,
        "no glyph lies below U+0041 in block 1"
    );
    assert_eq!(
        asset.glyph(0x43),
        None,
        "no glyph lies between U+0042 and U+0100"
    );
    assert_eq!(
        asset.glyph(0x80),
        None,
        "no glyph lies between the two blocks"
    );
    assert_eq!(asset.glyph(0x101), None, "no glyph lies above U+0100");
    assert_eq!(
        asset.glyph(0x140),
        None,
        "the block index reaches no glyph above the table"
    );
    assert_eq!(
        asset.glyph(0xFFFF),
        None,
        "the block index reaches no glyph far above the table"
    );
}

#[test]
fn kern_lookup_finds_a_pair_and_reports_a_pair_it_lacks() {
    let asset = sample();

    assert_eq!(
        asset.kern_value(0x41, 0x56),
        Some(-0.075),
        "the pair does not resolve"
    );
    assert_eq!(
        asset.kern_value(0x42, 0x41),
        Some(0.03125),
        "the pair does not resolve"
    );
    assert_eq!(
        asset.kern_value(0x41, 0x41),
        None,
        "no pair has left 0x41 and right 0x41"
    );
    assert_eq!(
        asset.kern_value(0x56, 0x41),
        None,
        "the pairs are ordered by left and right"
    );
    assert_eq!(
        asset.kern_value(0x41, 0x42),
        None,
        "no pair has left 0x41 and right 0x42"
    );
    assert_eq!(asset.kern_value(0x100, 0x41), None, "no pair names U+0100");
}

#[test]
fn the_block_index_holds_one_entry_per_64_codepoints_plus_a_sentinel() {
    let asset = sample();
    let glyphs = asset.glyphs();
    let highest = glyphs.last().expect("the sample holds a glyph").codepoint;
    let block_count = (highest >> 6) as usize + 1;

    assert_eq!(
        asset.blocks().len(),
        block_count + 1,
        "the block index holds one entry per 64 codepoints through the highest codepoint, plus the sentinel"
    );
    assert_eq!(
        *asset
            .blocks()
            .last()
            .expect("the block index holds a sentinel"),
        glyphs.len() as u32,
        "the sentinel is not the glyph count"
    );
    for (block, &start) in asset.blocks().iter().enumerate().take(block_count) {
        let expected = glyphs
            .iter()
            .position(|glyph| glyph.codepoint >= (block as u32) << 6)
            .unwrap_or(glyphs.len()) as u32;
        assert_eq!(
            start, expected,
            "block {block} does not hold the index of the first glyph at or above its start codepoint"
        );
    }
    assert_eq!(
        asset.blocks(),
        [0, 0, 2, 2, 2, 3],
        "the sample block index has the wrong shape"
    );
}

#[test]
fn the_payload_is_the_first_version_of_the_font_asset() {
    assert_eq!(FontAsset::VERSION, 1);
}

#[test]
fn new_orders_glyphs_and_kern_and_derives_blocks() {
    let asset = FontAsset::new(
        sample_metrics(),
        atlas_ref(),
        vec![
            glyph(0x100, 0.6),
            glyph(0x42, 0.2),
            glyph(0x41, 0.1),
            glyph(0x42, 0.9),
        ],
        vec![
            KernPair {
                left: 0x42,
                right: 0x41,
                value: 0.03125,
            },
            KernPair {
                left: 0x41,
                right: 0x56,
                value: -0.075,
            },
        ],
    );

    assert_eq!(
        asset
            .glyphs()
            .iter()
            .map(|glyph| glyph.codepoint)
            .collect::<Vec<_>>(),
        [0x41, 0x42, 0x100],
        "the glyph table is sorted by codepoint"
    );
    assert_eq!(
        asset.glyph(0x42).map(|glyph| glyph.advance),
        Some(0.2),
        "the first of two glyphs that share a codepoint is kept"
    );
    assert_eq!(
        asset.blocks(),
        [0, 0, 2, 2, 2, 3],
        "the block index is derived from the sorted glyphs"
    );
    assert_eq!(
        asset
            .kern()
            .iter()
            .map(|pair| (pair.left, pair.right))
            .collect::<Vec<_>>(),
        [(0x41, 0x56), (0x42, 0x41)],
        "the kerning table is sorted by left and right"
    );
}

#[test]
fn a_glyph_above_the_unicode_bound_costs_no_block() {
    let asset = FontAsset::new(
        sample_metrics(),
        atlas_ref(),
        vec![glyph(0x41, 0.1), glyph(0xFF_FFFF, 0.1)],
        Vec::new(),
    );

    assert_eq!(
        asset.blocks().len(),
        (0x10FFFFu32 >> 6) as usize + 2,
        "the block index ends at the highest Unicode codepoint, not at the bogus one"
    );
    assert_eq!(
        *asset
            .blocks()
            .last()
            .expect("the block index holds a sentinel"),
        1,
        "the sentinel counts only the Glyphs through the highest Unicode codepoint"
    );
    assert_eq!(
        asset.glyph(0x41).map(|glyph| glyph.codepoint),
        Some(0x41),
        "the valid glyph stays reachable"
    );
    assert_eq!(
        asset.glyph(0xFF_FFFF).map(|glyph| glyph.codepoint),
        None,
        "the block lookup reaches no glyph above U+10FFFF"
    );
}

#[test]
fn new_with_no_glyphs_gives_empty_blocks_and_no_lookup() {
    let asset = FontAsset::new(sample_metrics(), atlas_ref(), Vec::new(), Vec::new());

    assert!(asset.glyphs().is_empty(), "no glyphs are kept");
    assert!(
        asset.blocks().is_empty(),
        "no glyphs give an empty block index"
    );
    assert_eq!(asset.glyph(0x41), None, "no glyph resolves");
    assert_eq!(
        asset.kern_value(0x41, 0x56),
        None,
        "no kerning pair resolves"
    );
}

#[test]
fn the_payload_starts_with_the_five_metrics_values() {
    let payload = sample().write_to_vec().unwrap();
    let metrics = sample_metrics();
    let mut expected = Vec::new();
    for value in [
        metrics.ascender,
        metrics.descender,
        metrics.line_gap,
        metrics.space_advance,
        metrics.field_range_em,
    ] {
        expected.extend_from_slice(&value.to_le_bytes());
    }

    assert_eq!(
        payload.get(..20),
        Some(expected.as_slice()),
        "the metrics record serializes inline as five little-endian f32 values in field order"
    );
}
