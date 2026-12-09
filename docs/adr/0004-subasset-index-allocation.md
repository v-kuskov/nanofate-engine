# The builder allocates a subasset index when a processor requests a dependency

A processor that needs another asset calls the dependency API of the Asset Builder, and the call returns an Asset Ref. The Main Asset holds index 0. The first request of one build takes index 1, the second takes 2, and so on, in the order that the processor makes the requests. The index is final when the call returns, so a payload stores it as an ordinary value.

The alternative was to give the processor a token and to patch the real index into the payload afterwards. That needs a way to find every ref inside arbitrary payload bytes, and it puts the writer in the position of understanding every payload. The order of the requests is deterministic, because the processor makes them, so allocation at call time costs nothing.

The builder deduplicates on the source identity together with the canonical text of the resolved settings. The source identity is the path of a content file, or the name of an image inside a source file. A second request for the same source and the same settings returns the first ref, so one texture that three materials use is stored once. The alternative was to store a copy for every request, which silently grows a file. The settings belong to the key because a processor may ask for one source twice with two different settings, and a key of the source alone would drop the second set without a word.

A request carries the reference as the source file writes it, and the builder resolves it against the path of that source. A resolved path outside the content root is an error, so a source cannot reach the art directory of the machine that built it.

An Asset Ref holds no Asset Type Id. The table entry of the asset that it points at holds the type, so a reader checks the type where it decodes. The alternative was to repeat the type in every ref, which creates a second truth that can disagree with the table.

A Subasset is reachable only from its own Asset File. A ref to another file names that file by virtual path and reaches its Main Asset.

## Consequences

- A processor that changes the order of its requests changes every index in the file and every byte after the first difference. The order of the requests is part of what a processor promises.
- Two files that use the same source store two copies, because no asset is shared between files.
- An Asset Ref means something only inside the file that holds it. It does not survive a rebuild of different code.
- A request fails with a concrete error when the type that the config resolves for the source is not the type that the call asks for.
- A source may reach another source, so the builder keeps the stack of sources it is building. A request for a source that is already on the stack fails with a cycle error. Without that check the builder recurses until the stack ends, and a loader that walks refs bottom-up never terminates.
- The build report carries how many bytes the build wrote twice, because no asset is shared between files. The builder returns the report, and the tool that runs the build prints it.
