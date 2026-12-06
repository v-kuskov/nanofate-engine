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
A DCPK file. It contains a data region, a checksum block table, an index, a header, and a fixed trailer.

**Format Version**
The wire-format version a pack declares in its header and trailer. A reader accepts one version only.

**Content Version**
A number the packer sets for one build of content. Zero is invalid.

**Verification**
A check of stored bytes against the checksum block table. A read verifies each block it covers before it serves a byte.

**Entry**
A file record in a package index. It holds a relative path, an offset into the data region, and a storage kind.

**Storage Kind**
How an entry holds its bytes. A stored entry keeps them as they are. A Zstd entry keeps one compressed frame and records the raw and stored sizes.

**Checksum Block**
A 64 KiB piece of the data region. Its xxh3-64 hash is recorded in the checksum block table. The last block is shorter.

**Data Region**
The bytes from offset 0 up to the recorded data length. It holds entry payloads back to back. Padding and the index are outside it.

**Index**
The sorted entry list and the checksum block table. It starts on a 4 KiB boundary and comes before the header.

**Trailer**
The fixed record at the end of a pack. It locates the header and the index.

**Write Policy**
The mount flag that permits or forbids writes. A source must also accept writes.
