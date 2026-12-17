# Assets

The stored form of an asset and the access a reader has to it: the Bundle that holds every asset its Root Assets need, the Debug Bundle that a Debug cook writes in its place, the Member that an Asset Ref reaches inside either of them, the Asset Id that names one asset inside its Bundle, and the Asset Type Id that every asset carries. The Assets Pipeline cooks these files, and a reader opens one without the pipeline.

## Language

### Storage

**Bundle**:
The one file that a cook writes for one Bundle Name, holding every asset that its Root Assets need. A Bundle is one mapping, and a reference never leaves it, so one open makes every asset of it available. Every Bundle has the `asset` extension. Its payloads ascend by Asset Id, and its named entries ascend by name. An Asset Id names one entry, and a name names one entry. No entry holds a position of its own: a reader reaches an entry by its Asset Id or by its name, and it reaches no entry by its place in the file. The file is whole or absent: a Bundle that fails to cook leaves the file of the previous cook in place.
_Avoid_: asset bundle, asset archive, pack, asset blob

**Bundle Artifact**:
One of the two things that a cook writes for one Bundle Name: the Bundle file, or the Debug Bundle. The artifact follows from the path that a reader names, so a reader holds no form and asks a Bundle for none: the Debug Bundle at a location answers, and the Bundle file beside it answers when no Debug Bundle lies there.
_Avoid_: Bundle Form, form, variant, flavour

**Root Asset**:
The Member that a Root Declaration declares by name: the entry that the game asks for by that name. A Root Asset takes its name from the key of the Build Map, no name reaches two Root Assets of the project, and the Cooker refuses a repeated name before it writes any Bundle. The name is the whole of what marks a Root Asset: it is a Member like any other and it holds no position in the Bundle.
_Avoid_: main asset, primary asset, named asset, entry point

**Member**:
An asset that one Bundle holds. The Root Assets of a Bundle are Members, a processor names a Member such as the Models of a Model Collection Asset, and a Member that nothing names is reachable only through an Asset Ref. A source that two Bundles need becomes a Member of each, so a Member belongs to exactly one Bundle.
_Avoid_: subasset, embedded asset, inner asset, child asset

**CookedAssetData**:
The serialized payload of one Member: the Asset Type Id and the version that a reader decodes it by, the storage that says how the file holds it, and the name that reaches it, or no name. A cook packs one per Member, and the writer places it in the payload region, so it holds no position of its own: the layout gives that.
_Avoid_: part, chunk, payload record, asset blob

**BundledAssetInfo**:
The row of a Bundle's payload table: the Asset Id of one Member, the Asset Type Id and the version that its payload carries, the offset and the size where that payload lies, how the file stores it, and the name that reaches it, or no name. Only a Bundle has such a row, because a Debug Bundle holds one file per Member and names it by its Asset Id.
_Avoid_: member, member row, payload entry, asset header

**Asset Id**:
The value that names one asset inside its Bundle: a 128-bit hash of the Virtual Path of its source, or of the bytes of the content that a processor holds, together with the canonical text of the Processor Settings. The name of the processor is not part of it, so the hash is sound only while one settings type belongs to exactly one processor. A request carries its id before its asset exists, two requests that must share a Member compute one value, and the payloads of a Bundle ascend by it. No value is reserved: an id always names an asset.
_Avoid_: request identity, entry index, hash key, global id

**Asset Ref**:
The reference that a payload stores to a Member of its own Bundle: the Asset Type Id and the Asset Id of that Member, with no variant and no path. It carries the type, so a reader tells the type of a ref apart from the payload that holds it before it decodes anything, and a read as the wrong type fails with both types named.
_Avoid_: asset link, asset handle, pointer

**Asset Type Id**:
The UUID that one asset type carries and every asset of that type repeats, so a reader knows what it decodes before it decodes. It is not the identity of one asset: two assets of one type carry the same value.
_Avoid_: asset id, GUID, instance id

**Member Tree**:
The graph that the Members of a Bundle form, as the Asset Refs inside their payloads describe it: a Model Collection Asset above the Models that it names, and a Model Asset above the Image Assets of the texture slots of its materials, with the slot named on every edge. These two are the only kinds of edge, because no other payload holds an Asset Ref, and a Member that no Root Asset reaches still stands in the tree. A reader asks the tree for the refs of one Member and reads no raw byte to find them.
_Avoid_: dependency graph, asset graph, reference tree, hierarchy

### Debug Storage

**Debug Bundle**:
The directory that a cook writes for one Bundle Name when it runs in Debug mode: one Debug Mode Asset per Member, the Name Index of its names, and its Bundle Record. It lies beside the Bundle of the same Bundle Name, below the Output Tree, at the Bundle Name without its extension. A reader that names that location reads the Debug Bundle, and it reads the Bundle file beside it only when no Debug Bundle lies there.
_Avoid_: loose bundle, raw bundle, unpacked bundle, dev assets, debug folder

**Debug Mode Asset**:
The one file that holds one Member of a Debug Bundle: a header that names the Asset Type Id and the payload version, then the payload as its processor wrote it, with no compression and no alignment. Its file name is the Asset Id of its Member, and it holds no name.
_Avoid_: raw asset, loose asset, bin file, debug asset

**Name Index**:
The table of a Debug Bundle that gives each name the Asset Id of the Member that it reaches. A cook writes it from the Members that carry a name, so a name reaches one Member and a Member holds no name in its file.
_Avoid_: name table, manifest, lookup file

**Bundle Record**:
The record that a Debug Bundle keeps beside its Debug Mode Assets: the Dependency Edge of every Member, the Source Hash of every file that a cook packed it from, and the time that it last updated. A cook reads it to tell which Members it must pack again, and a reader reaches no payload through it.
_Avoid_: cache, manifest, metadata, asset database

**Dependency Edge**:
One recorded fact that a Member of a Debug Bundle was packed from another Member of it, such as the image Member that a Model was packed from. A cook records it, and a reader reads none of it.
_Avoid_: link, reference, parent, input
