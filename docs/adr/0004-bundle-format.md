# A Bundle is one file of two tables, addressed by the hash of source and settings

An asset used to load as one file per source, with references that walked a graph of files; we replaced that with one self-contained Bundle per Bundle Name, holding every asset its Root Assets need so a reference never leaves the file and one open makes all its assets available. A Bundle is two tables: payloads ascending by Asset Id and names ascending by name, with every payload, payload table and name table starting on a 4096-byte boundary. The Asset Id is a 128-bit hash of the source Virtual Path, or of the bytes of held content, together with the canonical text of the Processor Settings; the processor name is omitted because one settings type belongs to one processor and the canonical text names the processor first.

## Status

The Bundle Config shape described by an earlier version is superseded by ADR-0011; the Bundle format stands.

## Consequences

- The payload table follows from the Asset Ids, so two cooks of the same content write identical bytes, and cyclic Members terminate through the request map.
- A reference carries an Asset Type Id and an Asset Id, with no path or variant; a read as the wrong type fails and names both types.
- A Root Asset name is unique across the project, ASCII and at most 1024 characters, and is stored in the name table as an opaque name.
- A Bundle is self-contained, so a source that two Bundles need is cooked into both, and a failed cook leaves the previous Bundle file in place.
- The Processor Registry claims each settings type once; without that rule two processors sharing a settings type would give two assets one Asset Id.
- Settings are never stored in a Bundle; a reader decides nothing that the cook already decided.

## Considered options

- One file per source with cross-file references: a load walks a graph of files and the cook mirrors the source tree; rejected for one self-contained file per Bundle.
- A config chain with defaults and extension-selected processors: rejected because identity changed behind the author's back and one fact had two owners; ADR-0011 moved defaults and selection into Build Scripts.
