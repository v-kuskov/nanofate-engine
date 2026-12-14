# A held Member is not built from a Processor Entry row

One processor can ask for a Member that it already holds: a Model cooked from Geometry Content, or an image decoded from Image Content. The answer keeps those two kinds in `dependency::Member`, beside the source kind that the Processor Entry row drives. A review asked whether `dependency::Member` can be built from the `ProcessorEntry` row, so that a new held kind costs one edit in `registry.rs`. The answer is no. Three facts of each kind do not fit a row, and the split is content, not settings.

## The three facts

- The content type. `HeldTask` is bounded by `P: ContentProcessor<C, A>`, so the Task names its Content type `C`. The `Processor` enum and a Settings type name the Asset type `A` and no Content type. A row has no place for `C`.
- The Asset Id rule. A Model takes its id from `source_id`, which hashes the path of its source. An image takes its id from `blob_id`, which hashes the bytes of its content. These are one shape with two tags, and a row cannot state which tag a kind takes.
- The source and the Read Set. A Model owns a source and a Read Set, and its Task extends the Read Set of the import into the Read Set of the Member. An image borrows the source of the anchor that decoded it and owns no Read Set.

## Decision

Do not refactor `dependency::Member` to build from `ProcessorEntry`. The `Source` kind is already row-driven: it holds the entry and the built processor that the row gives. The settings types are uniform, so the split is content and not settings. Revisit this decision when a third held kind appears.

## Consequences

- The row keeps one meaning: it describes a processor of a source file and does not describe content that a processor holds.
- A new held kind adds its own constructor and match arm in `dependency.rs`. A new processor also adds its row in `registry.rs`.
- A third held kind is the point to inspect the common shape. If the new kind shows one, a row can state it.

## Considered options

- Build `Member` from the `ProcessorEntry` row. The row would carry content facts that it cannot state beside settings facts that it states well.
- One generic held kind over `S: Settings`. The settings type names its Asset and no Content, so the content type must come from somewhere else, and each kind still states its own facts.
- A Content associated type on `Settings`. Every processor would state a content type, including the ones that never hold content, and the source kind would carry it too.
