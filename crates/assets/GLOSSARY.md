# Assets

The stored form of an asset and the access a reader has to it: the Main Asset and the Subassets that one file holds, the Asset Ref that a payload stores to another asset, and the Asset Type Id that every asset carries. The Assets Pipeline writes these files, and a reader opens one without the pipeline.

## Language

### Storage

**Asset File**:
The one file that holds a Main Asset and its Subassets, at the mirror of the path of the source file it comes from. Every file has the `asset` extension.
_Avoid_: asset bundle, asset archive, asset blob

**Main Asset**:
The asset at index 0 of an Asset File: the one that its source file produces, and the only asset of that file that another file can name. The Assets Pipeline context calls it a Named Asset.
_Avoid_: root asset, primary asset

**Subasset**:
An asset in an Asset File at an index above 0. It stores no name and no settings, exactly one Asset File holds it, and two files may hold equal ones. A Subasset whose content lies in another source file is an Embedded Asset of the Assets Pipeline context.
_Avoid_: dependency asset, child asset

**Dependent Asset**:
The asset that an Asset Ref reaches: a Subasset of the same file, or the Main Asset of another file.
_Avoid_: dependency, target asset, referenced asset

**Asset Ref**:
The reference that a payload stores to a Dependent Asset: the Request Identity of a Subasset of its own Asset File, or the virtual path of another Asset File. It carries the Asset Type Id of the Dependent Asset that it reaches, so a reader tells the type of a ref apart from the payload that holds it before it opens any file.
_Avoid_: asset link, asset handle, asset id

**Request Identity**:
The value that names the request that produced an entry of an Asset File: the source path or the blob bytes, and the canonical text of the Processor Settings, under one hash function that this crate fixes. A request carries its identity before its entry exists, two requests that must share an entry compute one value, and the rows of a file ascend by it.
_Avoid_: entry index, slot, entry number

**Asset Type Id**:
The UUID that one asset type carries and every asset of that type repeats, so a reader knows what it decodes before it decodes. It is not the identity of one asset: two assets of one type carry the same value.
_Avoid_: asset id, GUID, instance id
