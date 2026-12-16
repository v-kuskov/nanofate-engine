# Fonts

This document gives the Font Asset design: what the runtime needs to draw and lay out text, the asset format that carries it, and the rules of the cook that writes it.
The field is MTSDF and the glyphs live in a texture atlas.

The terms follow `crates/assets/GLOSSARY.md` and `crates/assets-pipeline/GLOSSARY.md`.
The shader contract is the `msdfgen` one ([2]).

## 1. Runtime Contract

The game asks for text at N pixels per em. A font size in pixels is pixels per em.
Layout and drawing need no other input than the Font Asset and N.

- Scale: `px_per_em = N`. A length in em units becomes `length * N` pixels.
- Pen: each Glyph advances the pen by `advance * N`. A pair of codepoints adds `kern.value * N`.
- Quad: `plane_bounds` in em units become the quad corners. The quad maps onto the glyph's field rect in the atlas layer.
- Line: each line adds `(ascender - descender + line_gap) * N` pixels.
- Shader: `sd = median(rgb)`, `opacity = clamp(field_range_em * N * (sd - 0.5) + 0.5, 0, 1)`. Sample the atlas as linear data, with linear filtering and no mip.
- Minimum size: the ramp holds while `field_range_em * N >= 2` ([2]). Below that the shader saturates and the glyph aliases. The cook writes `field_range_em` so the game knows its floor.

## 2. Asset Format

One Font Asset payload, one Image Asset for the atlas.

### 2.1 Header

| Field | Type | Meaning |
| --- | --- | --- |
| `ascender`, `descender`, `line_gap` | `f32` | Vertical metrics in em units. The `OS/2` typographic set when `USE_TYPO_METRICS` is set, otherwise `hhea` ([6], [7]). |
| `space_advance` | `f32` | Advance of U+0020 in em units. Space has no Glyph entry. |
| `field_range_em` | `f32` | The Distance Range divided by the cooked em. The shader multiplies it by N. |
| `atlas` | `AssetRef` | The Image Asset whose array layers are the atlas pages. |
| `blocks` | `Vec<u32>` | Lookup index. See section 2.4. |
| `glyphs` | `Vec<Glyph>` | Sorted by codepoint. The coverage truth. |
| `kern` | `Vec<KernPair>` | Sorted by `(left, right)` codepoint. |

`Asset`: `VERSION = 1`, `COMPRESSION = Zstd { level: 20 }`.

### 2.2 Glyph

34 bytes plus 2 bytes of padding. No pointer, no string.

| Field | Type | Meaning |
| --- | --- | --- |
| `codepoint` | `u32` | Sort key. |
| `advance` | `f32` | Em units. |
| `plane_bounds` | `[f32; 4]` | `left, top, right, bottom` in em units, from the cursor origin, y up. The field box, not the ink box. |
| `layer` | `u16` | Atlas layer (page). |
| `x`, `y` | `u16` | Field rect origin in page texels. |
| `w`, `h` | `u16` | Field rect extent in page texels. |

`plane_bounds` matches the field rect exactly: `right - left = w / size` and `top - bottom = h / size`, where `size` is the cooked em in texels (section 3.1). The quad then maps to the rect with no offset.

### 2.3 KernPair

12 bytes: `left: u32`, `right: u32`, `value: f32` in em units.
Pairs come from `GPOS` pair adjustment, else from the `kern` table ([10]). Only pairs whose two codepoints are both in the glyph table are stored. A font that maps more than 5000 glyphs carries no kerning pairs, because CJK pair kerning is rare and the table would grow without gain.

### 2.4 Lookup

`blocks` has one entry per 64 codepoints from 0 through the highest cooked codepoint, at most U+10FFFF, plus one sentinel equal to the count of Glyphs through that codepoint.
`blocks[b]` is the index of the first Glyph whose codepoint is at or above `b * 64`.

Lookup of codepoint `cp`:
1. Read `i = blocks[cp >> 6]`.
2. Scan `glyphs[i..]` while `glyphs[j].codepoint < cp`.
3. If `glyphs[j].codepoint == cp`, that is the Glyph. Otherwise the font has no glyph for `cp`.

One array read and a short scan inside one block. The array of a full CJK zone is about 1.6 KB and stays in cache.
The glyph array is one contiguous block; a text run walks it in ascending codepoint order and mostly stays in one cache line.

## 3. Cook

### 3.1 Processor Settings

The `font` processor declares two fields:

| Field | Kind | Meaning |
| --- | --- | --- |
| `size` | integer, 8 through 40 | Pixels per em the asset is designed for. |
| `zones` | table | Name to range text, for example `latin = "U+0020..U+007E"`. |

The cooked em in texels is `size`, which is the pixels per em. The range, the rects, and the atlas layout follow from it (section 3.2).

### 3.2 Derivation

The cell cap is 48 by 48 texels per glyph, and the Distance Range sits on every side of the glyph box.

1. Resolve the zones into one set of codepoints. Overlap merges. A mapped codepoint with no contour gets no Glyph entry.
2. Read the glyph boxes. `worst` is the largest of `width_em` and `height_em` over the set.
3. `range = floor((48 - ceil(worst * size)) / 2)`. The cook fails when `range < 2`, naming the glyph and the `size` to lower.
4. `field_range_em = range / size`.
5. A Glyph with no contour keeps no entry; the space advance goes to the header.
6. A zone that yields no glyph is dropped with a warning.

Example at `size = 32`: OpenSans worst 1.140 em gives `ceil(36.5) = 37`, `range = 5`, `field_range_em = 0.156`, sharp floor 12.8 px. Microsoft YaHei worst 1.227 em gives `ceil(39.3) = 40`, `range = 4`, `field_range_em = 0.125`, sharp floor 16 px.

### 3.3 Pipeline

- **Font Content**: the parsed tables of one `.ttf` or `.otf`: metrics, `cmap`, `hmtx`, outlines, kerning pairs. `ttf-parser` reads all of them. The importer checks the extension, reads the file once, and records it in the Read Set.
- **Processor**: builds the glyph set and their boxes, computes the range, generates one MTSDF per glyph with `fdsm` (`generate_mtsdf`, error correction, sign correction), places the rects in the atlas pages, and requests the page set as one Image Asset through the Dependency Context (`Held::image`, purpose `NonColor`, `mips: false`, `compression: false`). `fdsm` generates and corrects the field in 32-bit floats, then converts it to the eight-bit texels of the atlas.
- **Atlas pages**: one Image Asset with one array layer per page, 1024 by 1024 texels, `Rgba8Unorm` (MTSDF has four channels; the purpose `NonColor` selects the linear format). Packing is shelf packing: sort by rect height, fill rows, start a new layer at the page end. Measured on 21814 boxes at `size = 32`: 95.9% fill. A 2-texel gap separates rects so bilinear filtering never reads a neighbour.
- **Layer limit**: 256 array layers (Vulkan guarantee). The cook fails above it.
- **Kerning**: `ttf-parser` reads `GPOS` pair adjustment and the `kern` table directly; no shaper is needed.

### 3.4 What the Cook Does Not Do

- No shaping: no ligatures, no combining marks, no contextual forms. Lookup is one codepoint to one Glyph.
- No variable-font axes: the default instance is baked.
- No fallback chain: a missing codepoint is a game decision.

## 4. Requirements

- A Glyph rect is no more than 48 by 48 texels.
- Every stored distance stays at least two texels of the limit from the neighbouring edge of the same colour ([35]).
- A codepoint either has a Glyph or has none; no placeholder entry.
- `plane_bounds` and the field rect agree by construction.
- The runtime performs no division by `units_per_em`; every length is an em fraction and the scale is N.
- The glyph table is sorted and fixed-size, so lookup is an index read and a scan, and a run walks one array.

## 5. References

1. Valve, C. Green, *Improved Alpha-Tested Magnification for Vector Textures and Special Effects*, SIGGRAPH 2007. https://cdn.akamai.steamstatic.com/apps/valve/2007/SIGGRAPH2007_AlphaTestedMagnification.pdf
2. Chlumsky, `msdfgen` README. https://github.com/Chlumsky/msdfgen/blob/master/README.md — SDF/MSDF/MTSDF, median, `screenPxRange`, linear sampling.
3. Chlumsky, `msdf-atlas-gen` README. https://github.com/Chlumsky/msdf-atlas-gen/blob/master/README.md — atlas types, `-pxrange`, `-outerpxpadding`.
4. Chlumsky, Sloup, Šimeček, *Improved Corners with Multi-Channel Signed Distance Fields*, CGF 37(1), 2018.
5. OpenType, `head` table. https://learn.microsoft.com/en-us/typography/opentype/spec/head
6. OpenType, `hhea` table. https://learn.microsoft.com/en-us/typography/opentype/spec/hhea
7. OpenType, `OS/2` table. https://learn.microsoft.com/en-us/typography/opentype/spec/os2
8. OpenType, `hmtx` table. https://learn.microsoft.com/en-us/typography/opentype/spec/hmtx
9. OpenType, `cmap` table. https://learn.microsoft.com/en-us/typography/opentype/spec/cmap
10. OpenType, `GPOS` table. https://learn.microsoft.com/en-us/typography/opentype/spec/gpos
11. Unicode, `Blocks.txt`. https://www.unicode.org/Public/18.0.0/ucd/Blocks.txt
12. `ttf-parser` 0.25.1 — `gpos.rs`, `kern.rs`. https://docs.rs/ttf-parser
13. `fdsm` 0.8.0, MIT. https://docs.rs/crate/fdsm/latest/source/
14. Chlumsky, msdf-atlas-gen discussion 22 — two edges of the same colour must stay two field texels apart. https://github.com/Chlumsky/msdf-atlas-gen/discussions/22
15. `crates/assets/src/image.rs` — `ImageAsset`, `ImageAssetFormat`, `ImageAssetPurpose`.
16. `crates/assets-pipeline/src/processor/image.rs` — `ImageSettings`, `Encoder`.
17. `crates/assets-pipeline/src/dependency.rs` — `DependencyContext`, `Held::image`.
18. `docs/adr/0012-multi-layer-image-asset.md` — array layers on the Image Asset.
19. WickedEngine `wiFont.cpp` — per-size glyph cache keyed by codepoint, height, style, SDF flag; glyph holds offsets and UVs.
20. SpartanEngine `source/font/Glyph.h` — glyph holds offsets, size, advance, UVs; font holds an atlas and a glyph map.
21. Torque3D `Engine/source/gfx/gFont.h` and `platformFont.h` — `CharInfo` holds sheet index, offset, size, origin, increment; font holds metrics and texture sheets.
