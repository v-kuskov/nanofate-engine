# The cooker allocates a subasset index when a processor requests a dependency

A processor that needs another asset calls the dependency API of the Asset Cooker, and the call returns an Asset Ref. The Main Asset holds index 0. The first request of one cook takes index 1, the second takes 2, and so on, in the order that the processor makes the requests. The index is final when the call returns, so a payload stores it as an ordinary value.

The alternative was to give the processor a token and to patch the real index into the payload afterwards. That needs a way to find every ref inside arbitrary payload bytes, and it puts the writer in the position of understanding every payload. The order of the requests is deterministic, because the processor makes them, so allocation at call time costs nothing.

The cooker deduplicates on the source identity together with the canonical text of the resolved settings. The source identity is the path of a content file, or the name of an image inside a source file. A second request for the same source and the same settings returns the first ref, so one texture that three materials use is stored once. The alternative was to store a copy for every request, which silently grows a file. The settings belong to the key because a processor may ask for one source twice with two different settings, and a key of the source alone would drop the second set without a word.

A request carries the reference as the source file writes it, and the cooker resolves it against the path of that source. A resolved path outside the content root is an error, so a source cannot reach the art directory of the machine that cooked it.

An Asset Ref holds the Asset Type Id of the asset that it reaches. The table entry of the asset that it points at holds the type too, so the two can disagree, and that is the point: a ref that is read as another type is told apart from the payload that holds it, and the error names the type of the ref instead of the file it names. A local ref also agrees with the entry that it names, and an error says which of the two disagreed. The alternative was to let the table be the only truth, which leaves a ref to another file unchecked until a reader opens the file and decodes it, and then the error names the target rather than the ref.

A Subasset is reachable only from its own Asset File. A ref to another file names that file by virtual path and reaches its Main Asset.

## Consequences

- A processor that changes the order of its requests changes every index in the file and every byte after the first difference. The order of the requests is part of what a processor promises.
- Two files that use the same source store two copies, because no asset is shared between files.
- An Asset Ref means something only inside the file that holds it. It does not survive a cook of different code, and it is rejected when the type of the ref is not the type that a reader asks for.
- The type id in a ref is a second truth beside the table, kept in step by the cook: one writes both, and a file that disagrees with itself is a corrupt file, not a design that a reader has to reconcile.
- A request fails with a concrete error when the type that the config resolves for the source is not the type that the call asks for.
- A source may reach another source, so the cooker keeps the stack of sources it is cooking. A request for a source that is already on the stack fails with a cycle error. Without that check the cooker recurses until the stack ends, and a loader that walks refs bottom-up never terminates.
- The cook report carries how many bytes the cook wrote twice, because no asset is shared between files. The cooker returns the report, and the tool that runs the cook prints it.
