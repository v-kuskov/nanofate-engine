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
The entries of one directory in the virtual namespace. A Listing merges the entries of every Source at the Mounts that cover the directory, it takes the kind of an entry from the first Source that has it, and it names its entries in name order.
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

**Directory Source**:
A Source backed by a physical directory. It reads through a symlink only while the link stays inside the root, and it refuses a path that resolves outside the root with permission-denied, because an escape is not a miss. A symlink that names nothing reads as a file that does not open.
_Avoid_: folder source, disk source

**Memory Source**:
A Source backed by an in-memory file map. It accepts writes.
_Avoid_: RAM source, virtual source
