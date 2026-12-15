// SPDX-License-Identifier: GPL-3.0-or-later

//! The atlas layout: shelf packing of the Glyph field rects into Atlas Pages
//! and the hash of the cooked pages.

use assets::{BlobHash, ImageAssetPurpose, blob_hash_parts};
use image::RgbaImage;

use crate::{AssetProcessingError, processor::ImageSettings};

/// The extent of one Atlas Page, in texels.
pub(crate) const PAGE_SIZE: u32 = 1024;

/// The largest number of Atlas Pages that the array layers of one Image Asset
/// holds: the Vulkan guarantee.
const MAX_LAYERS: u32 = 256;

/// The gap, in texels, between neighbouring Glyph rects of an atlas page.
const RECT_GAP: u16 = 2;

/// One Glyph rect placed on an Atlas Page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placement {
    pub index: usize,
    pub layer: u32,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

/// The atlas layout: shelf packing into 1024 by 1024 pages, one array layer per
/// page.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AtlasLayout;

impl AtlasLayout {
    /// Places every rect, sorted by height descending then codepoint; returns
    /// placements in the input order (by index).
    ///
    /// Rows fill the page width, and a row ends where the next rect does not
    /// fit. A new Atlas Page starts when the next row does not fit the page
    /// height. Fails when a rect is larger than a page or when the rects need
    /// more than the 256 array layers of an Image Asset.
    pub(crate) fn place(rects: &[(u32, u16, u16)]) -> Result<Vec<Placement>, AssetProcessingError> {
        for &(codepoint, w, h) in rects {
            if u32::from(w) > PAGE_SIZE || u32::from(h) > PAGE_SIZE {
                return Err(AssetProcessingError::RectTooLarge {
                    codepoint,
                    w: u32::from(w),
                    h: u32::from(h),
                });
            }
        }
        let mut order: Vec<usize> = (0..rects.len()).collect();
        order.sort_by(|&left, &right| {
            let height = |index: usize| rects[index].2;
            height(right)
                .cmp(&height(left))
                .then_with(|| rects[left].0.cmp(&rects[right].0))
        });
        let gap = u32::from(RECT_GAP);
        let mut layer = 0u32;
        let mut x = 0u32;
        let mut y = 0u32;
        let mut row_height = 0u32;
        let mut placements = Vec::with_capacity(rects.len());
        for index in order {
            let (_, w, h) = rects[index];
            let (w, h) = (u32::from(w), u32::from(h));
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
            placements.push(Placement {
                index,
                layer,
                x: x as u16,
                y: y as u16,
                w: w as u16,
                h: h as u16,
            });
            x += w + gap;
            row_height = row_height.max(h);
        }
        let layers = layer + 1;
        if layers > MAX_LAYERS {
            return Err(AssetProcessingError::LayerLimit { layers });
        }
        placements.sort_by_key(|placement| placement.index);
        Ok(placements)
    }

    /// Returns the number of Atlas Pages that the placements occupy: one more
    /// than the highest layer, and one when there are no placements.
    pub(crate) fn layers(placements: &[Placement]) -> u32 {
        placements
            .iter()
            .map(|placement| placement.layer)
            .max()
            .map_or(1, |layer| layer + 1)
    }

    /// Returns `layers` blank Atlas Pages of PAGE_SIZE by PAGE_SIZE texels.
    pub(crate) fn pages(layers: u32) -> Vec<RgbaImage> {
        (0..layers)
            .map(|_| RgbaImage::from_pixel(PAGE_SIZE, PAGE_SIZE, image::Rgba([0, 0, 0, 0])))
            .collect()
    }

    /// Returns the settings of the atlas Image Asset: linear data without mip
    /// levels and without compression.
    pub(crate) fn image_settings() -> ImageSettings {
        ImageSettings {
            purpose: ImageAssetPurpose::NonColor,
            mips: false,
            compression: false,
        }
    }

    /// Returns the hash of the atlas texel bytes of every page.
    ///
    /// Each page is one part of `blob_hash_parts`, so the hash covers the
    /// pages without concatenating them. The value therefore depends on the
    /// page boundaries and equals `blob_hash` only for a single page. Two Font
    /// Assets with equal settings and equal zones cook equal pages, so they
    /// name one atlas Image Asset; the pages hold the cooked bytes, so the hash
    /// follows from the pixels and not from the source path.
    pub(crate) fn pages_hash(pages: &[RgbaImage]) -> BlobHash {
        let parts: Vec<&[u8]> = pages.iter().map(|page| page.as_raw().as_slice()).collect();
        blob_hash_parts(&parts)
    }
}

#[cfg(test)]
mod tests {
    use assets::blob_hash_parts;
    use image::RgbaImage;

    use super::{AtlasLayout, PAGE_SIZE, Placement};
    use crate::AssetProcessingError;

    #[test]
    fn a_rect_larger_than_a_page_is_rejected() {
        let result = AtlasLayout::place(&[(0x41, 10, 10), (0x42, 1025, 10)]);
        assert!(
            matches!(
                result,
                Err(AssetProcessingError::RectTooLarge {
                    codepoint: 0x42,
                    w: 1025,
                    h: 10
                })
            ),
            "a rect wider than the page names its Glyph and its extent"
        );
    }

    #[test]
    fn shelf_packing_keeps_the_gap_and_stays_in_page_bounds() {
        let rects = [
            (0x41, 512, 300),
            (0x42, 512, 300),
            (0x43, 512, 300),
            (0x44, 512, 300),
        ];
        let placements = AtlasLayout::place(&rects).expect("four rects fit two pages");
        let layers = AtlasLayout::layers(&placements);
        assert_eq!(layers, 2, "the fourth rect starts a second Atlas Page");
        for placement in &placements {
            assert!(
                u32::from(placement.x) + u32::from(placement.w) <= PAGE_SIZE,
                "the rect {} stays inside the page width",
                placement.index
            );
            assert!(
                u32::from(placement.y) + u32::from(placement.h) <= PAGE_SIZE,
                "the rect {} stays inside the page height",
                placement.index
            );
        }
        for (position, left) in placements.iter().enumerate() {
            for right in &placements[position + 1..] {
                if left.layer != right.layer {
                    continue;
                }
                let apart_x = u32::from(right.x) >= u32::from(left.x) + u32::from(left.w) + 2
                    || u32::from(left.x) >= u32::from(right.x) + u32::from(right.w) + 2;
                let apart_y = u32::from(right.y) >= u32::from(left.y) + u32::from(left.h) + 2
                    || u32::from(left.y) >= u32::from(right.y) + u32::from(right.h) + 2;
                assert!(
                    apart_x || apart_y,
                    "the rects {} and {} keep the two texel gap",
                    left.index,
                    right.index
                );
            }
        }
    }

    #[test]
    fn more_than_the_layer_limit_is_rejected() {
        let rects: Vec<(u32, u16, u16)> = (0..=256)
            .map(|codepoint| (codepoint, PAGE_SIZE as u16, PAGE_SIZE as u16))
            .collect();
        let result = AtlasLayout::place(&rects);
        assert!(
            matches!(result, Err(AssetProcessingError::LayerLimit { layers }) if layers == 257),
            "a page per full page rect needs 257 layers"
        );
    }

    #[test]
    fn placements_come_back_in_input_index_order() {
        let rects = [(0x43, 10, 50), (0x42, 10, 50), (0x41, 10, 200)];
        let placements = AtlasLayout::place(&rects).expect("three rects fit one page");
        for (position, placement) in placements.iter().enumerate() {
            assert_eq!(
                placement.index, position,
                "the placement at position {position} names its input index"
            );
        }
        assert_eq!(
            placements[2].x, 0,
            "the tallest rect opens the page at the left edge"
        );
        assert_eq!(
            placements[1].x, 12,
            "the lower codepoint of the two equal heights follows it after the gap"
        );
        assert_eq!(
            placements[0].x, 24,
            "the higher codepoint of the two equal heights follows that one"
        );
    }

    #[test]
    fn the_layout_reports_one_layer_without_placements() {
        let placements: Vec<Placement> = Vec::new();
        assert_eq!(
            AtlasLayout::layers(&placements),
            1,
            "an empty layout still names one Atlas Page"
        );
        let pages = AtlasLayout::pages(2);
        assert_eq!(pages.len(), 2, "the layout builds one page per layer");
        assert_eq!(
            pages[0].dimensions(),
            (PAGE_SIZE, PAGE_SIZE),
            "one Atlas Page is 1024 by 1024 texels"
        );
    }

    #[test]
    fn the_pages_hash_covers_each_page_as_one_part() {
        let pages = AtlasLayout::pages(2);
        let hash = AtlasLayout::pages_hash(&pages);
        let parts: Vec<&[u8]> = pages.iter().map(|page| page.as_raw().as_slice()).collect();
        assert_eq!(
            hash,
            blob_hash_parts(&parts),
            "the hash covers every page as one part"
        );
        assert_eq!(
            AtlasLayout::pages_hash(&[]),
            blob_hash_parts(&[]),
            "the hash of no page is the hash of no part"
        );
        let blank = RgbaImage::from_pixel(PAGE_SIZE, PAGE_SIZE, image::Rgba([0, 0, 0, 0]));
        assert_eq!(
            AtlasLayout::pages_hash(&pages),
            AtlasLayout::pages_hash(&[blank.clone(), blank]),
            "equal pages share one hash"
        );
    }
}
