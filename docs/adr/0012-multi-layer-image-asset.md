# An Image Asset holds array layers, and a Font Asset holds one Image Asset

An Image Asset was one 2D Image with one layer, and a glyph atlas needs a page per glyph set. We add a layer count to the Image Asset and let its Texel Data hold the layers one after another, each layer with its full Mip chain, so one Font Asset names one Image Asset and each Glyph names a layer index in its rectangle. The stored form is layer-major: layer 0 and all its Mip Levels, then layer 1 and all its Mip Levels, and so on.

## Status

Accepted. The Image Asset payload version rises from 2 to 3, and the old layout is not read.

## Consequences

- `ImageContent` holds one or more layers of one size and one format, so the image processor writes one Image Asset per content value and the layer count is the content's, not a setting.
- `ImageAsset::size` returns `ImageSize::image2d_array` when the layer count is above one and `ImageSize::image2d` when it is one.
- `ImageAsset::get` reaches every layer, so a caller uploads the whole chain in one copy.
- A Font Asset holds one Asset Ref to the atlas Image Asset. A Glyph rectangle holds the layer index, so the renderer reads the layer the rectangle names.
- Two Font Assets with equal settings and equal zones share one atlas Image Asset, because the Asset Id of a held image follows from the bytes and the settings.

## Considered options

- One Image Asset per atlas page: rejected because a Font Asset with a large CJK zone would hold dozens of Asset Refs and the renderer would bind dozens of images.
- A new atlas asset type beside the Image Asset: rejected because the format, the mip rules, and the upload path are the ones the Image Asset already owns.
