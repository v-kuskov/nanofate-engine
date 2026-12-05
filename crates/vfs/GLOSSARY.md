# VFS Glossary

## Terms

**Virtual File System**
A namespace of virtual paths. It resolves each path through an ordered list of mounts.

**Virtual Path**
An absolute, normalized path in the virtual namespace. It uses `/` and lowercase ASCII. It cannot contain `.` or `..`.

**Mount Point**
A virtual path where a source attaches. A mount point matches only at a component boundary.

**Mount**
A binding between a mount point, a source, a priority, and a write policy. A mount point and priority pair is unique.

**Mount Priority**
A number that orders mounts with the same mount point. A higher number wins.

**Fall-through**
The rule that a missing path continues to the next covering mount. An error other than `NotFound` stops the search.

**Source**
A read target for the VFS. A source can also accept writes. A source sees paths relative to its mount point.

**Relative Path**
The part of a virtual path below a mount point. The empty relative path is the mount root.

**Directory Source**
A source backed by a physical directory.

**Memory Source**
A source backed by an in-memory file map.

**Pack Source**
A source backed by a memory-mapped pack.

**Pack**
A DCPK file. It contains data chunks, an index, a header, and a fixed trailer.

**Format Version**
The wire-format version a pack declares in its header and trailer. A reader accepts one version only.

**Content Version**
A number the packer sets for one build of content. Zero is invalid.

**Verification**
A check of stored bytes against the hashes a pack records. A full verification reads every entry. A partial verification reads none.

**Entry**
A file record in a package index. It holds a relative path, a size and storage enum, a chunk span, and an optional content hash.

**Chunk**
A data block in a package. A chunk belongs to one entry and uses that entry's storage. Its checksum is present only for Zstd chunks. It has a raw size and a stored size.

**Index**
The sorted entry list and chunk list. It starts on a 4 KiB boundary and comes before the header.

**Trailer**
The fixed record at the end of a pack. It locates the header and the index.

**Content Hash**
An optional xxh3-64 hash of an entry's uncompressed bytes.

**Chunk Checksum**
An xxh32 checksum of a chunk's stored bytes.

**Batch Load**
A group of file reads that start together and return one result per path in input order.

**Range Read**
A read of a byte range inside one file. It does not move the file cursor.

**Write Policy**
The mount flag that permits or forbids writes. A source must also accept writes.
