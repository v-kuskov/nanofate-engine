# The VFS serves files; a Bundle is the one archive

The VFS used to know two kinds of archive. A Directory Source served the files on disk, and a Pack Source served a pack: a DCPK file that the `packer` tool wrote from a manifest, with its own format, its own writer and its own mount. A Bundle already holds every asset that its Root Assets need (ADR-0004). A pack held the same thing in a second shape, so two formats meant two writers, two readers and two sets of rules that had to agree. We deleted the pack, the `packer` crate and the Pack Source. The VFS now serves files, and a Bundle is the one archive.

## The VFS

- A path reaches a file. A source opens the file, maps it, and returns the bytes; the bytes own the mapping (ADR-0002). A source returns a listing, the bytes of a file, or an error. It reads nothing inside the bytes.
- The VFS holds no concept of an archive. It does not know an Asset Id, a table, a payload or a Bundle. It resolves a path and answers.
- A Directory Source keeps every path inside its root. A path that leaves the root is a permission denial, not a miss, because a denial stops the Ordered Read Walk and a miss does not.
- A Memory Source serves the bytes that a caller holds. It is the seam that the tests use.

## A Bundle

- A Bundle is one file that holds every asset that its Root Assets need (ADR-0004). The asset layer owns it: the tables, the Asset Ids, the name table and the self-containment rule.
- A reader of a Bundle opens the file itself. Inspection therefore needs no mount and no VFS, and it works on a Bundle that the cook would refuse. A Debug Bundle is a directory of many files, so its reader lists and loads those files through the VFS: a Bundle file needs no mount, and a Debug Bundle needs one.
- The cook writes a Bundle and the game reads it. Neither path goes through a pack.

## Consequences

- ADR-0002 stands for the memory-mapped load: a load returns bytes that own the mapping, a live load blocks a direct write on Windows, and a save renames over the target. Its Pack Source clause and its reason to keep a pack at one mapping no longer apply, because no pack exists.
- The `packer` crate, the DCPK format and the Pack Source term are gone. The VFS glossary names two sources.
- A tool that lists or checks assets reads a Bundle directly. `bundle-inspect` is that tool.
- A pack that someone still holds does not open. Nothing converts it, and the cook writes Bundles.
