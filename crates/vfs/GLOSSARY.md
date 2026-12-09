# VFS

The virtual file system of the game: one namespace of Virtual Paths, served by the Sources that the Mounts attach.

## Language

### Operations

**Load**:
The read of one whole file through the Virtual File System. A Load runs the Ordered Read Walk and returns the bytes of the first Source that answers.
_Avoid_: fetch, get, open

**Save**:
The write of one whole file through the Virtual File System. A Save runs the Ordered Write Walk.
_Avoid_: store, persist, flush

**Remove**:
The deletion of one whole file through the Virtual File System. A Remove runs the Ordered Write Walk.
_Avoid_: delete, erase, drop

**Listing**:
The entries of one directory in the virtual namespace. A Listing merges the entries of every Source at the Mounts that cover the directory, and it takes the kind of an entry from the first Source that has it.
_Avoid_: directory listing, readdir, index

### Namespace

**Virtual File System**:
A namespace of Virtual Paths. It resolves each path through its Mounts.
_Avoid_: filesystem, asset system, resource system

**Virtual Path**:
An absolute, normalized path in the virtual namespace. It starts with `/`, it holds only lowercase ASCII letters, digits, `.`, `_`, and `-`, and it holds no `.` or `..` component.
_Avoid_: absolute path, game path, resource path

**Mount Point**:
The Virtual Path where the Sources of a Mount attach. A Mount Point covers a Virtual Path when the path is the point or lies below it, so a Mount Point matches only at a component boundary.
_Avoid_: root, prefix, directory

**Relative Path**:
The part of a Virtual Path below a Mount Point. The empty Relative Path is the root of the Mount Point.
_Avoid_: subpath, remainder, local path

**Default Endpoint**:
A Mount Point that the builder serves without being asked: `/user` for the data directory of the user and `/cache` for the cache directory of the user. A Default Endpoint directory appears on its first write.
_Avoid_: default mount, built-in path, system mount

### Mounts

**Mount**:
A Mount Point with an ordered list of Sources. The order is the whole rule: the first Source answers first. A second Mount at the same Mount Point appends its Sources to that list.
_Avoid_: volume, layer, root

**Ordered Read Walk**:
How a Load visits the Mounts that cover a Virtual Path: the deepest Mount Point first, then the next, and each Source of a Mount in list order. The first Source that does not answer not-found answers. Any other error stops the walk.
_Avoid_: fall-through, fallback, search order, shadowing

**Ordered Write Walk**:
How a Save or a Remove visits the Mounts that cover a Virtual Path: the deepest Mount Point first, then the next, and each Source of a Mount in list order. The first Source that does not answer permission-denied accepts the change. Any other error stops the walk, and a walk that every Source refuses answers permission-denied.
_Avoid_: fall-through, priority, write order

### Sources

**Source**:
A read and write target of the Virtual File System. A Source sees Relative Paths, and a Source that refuses writes or removals answers permission-denied.
_Avoid_: backend, provider, driver

**Write Policy**:
Whether a Source accepts writes and removals or refuses them. A Source states its Write Policy when it is built.
_Avoid_: write mode, writability, mount flag

**Directory Source**:
A Source backed by a physical directory. It states its Write Policy when it is built.
_Avoid_: folder source, disk source

**Symlink**:
A physical entry of a Directory Source that points somewhere else. A Directory Source reports a Symlink as a Symlink, and it refuses to read through one, so no read leaves the tree.
_Avoid_: link, shortcut, junction

**Memory Source**:
A Source backed by an in-memory file map. It accepts writes.
_Avoid_: RAM source, virtual source

**Pack Source**:
A Source backed by one memory-mapped Pack. It refuses writes.
_Avoid_: archive source, pak source

### Pack

**Pack**:
A DCPK file: a Data Region, an Index, a header, and a fixed Trailer.
_Avoid_: archive, pak, bundle

**Format Version**:
The wire-format version that a Pack declares in its header and its Trailer. A reader accepts one version only.
_Avoid_: file version, pack format

**Pack Version**:
A number that the packer sets for one build of content. Zero is invalid.
_Avoid_: content version, build number

**Entry**:
A file record in an Index. It holds a Relative Path, an offset into the Data Region, and a length.
_Avoid_: file record, node

**Data Region**:
The bytes from offset 0 up to the recorded data length. It holds the payloads of the Entries back to back, and padding and the Index lie outside it.
_Avoid_: blob, payload area

**Index**:
The sorted list of Entries. It starts on a 4 KiB boundary and comes before the header.
_Avoid_: table of contents, entry table

**Trailer**:
The fixed record at the end of a Pack. It locates the header and the Index.
_Avoid_: footer, end record
