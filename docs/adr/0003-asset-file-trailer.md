# An asset file ends with a trailer that locates its table

An asset file holds one Main Asset and its Subassets. The payloads start at the first byte of the file, and each payload starts on a 4096-byte boundary. The table follows them on a 4096-byte boundary, and a fixed trailer ends the file. The trailer carries the magic, the format version, the table offset, the table size, and the entry count. The file has no header.

The trailer removes the need for a header. A writer that starts at the first byte does not know an offset until it has written the payload, so a header would force a write, a seek back, and a second write. The trailer also lets a reader find the table from the end of the file.

An entry carries the Asset Type Id, the type version, the offset, and a Storage value. Storage is an enum: `Stored { size }` or `Zstd { uncompressed, compressed }`. The alternative was a flat offset, a compressed size, and an uncompressed size. That form cannot tell a stored payload from a compressed one when the two sizes are equal, which happens whenever compression does not shrink the payload. The enum also leaves room for another method without a new format version.

The compression of an asset type is a constant of that type, beside its Asset Type Id and its version. The alternative was a setting per asset. We rejected it because two assets of one type would then be written differently, and because a cook would have to remember which method it used for each one. The constant governs the writer only. The Storage value in the entry says how a payload is stored, so a reader that meets another method on a type it knows still gets the bytes out, and it never compares the two.

Nothing in the file is a timestamp, an identity, or a hash. The same content and the same settings give the same bytes.

## Consequences

- A small payload costs up to 4095 bytes of padding, because every payload starts on a 4096-byte boundary. That boundary is what makes a stored payload a slice of one mapping.
- A stored payload is a slice of the mapping. A compressed payload needs one decode and one allocation before a reader can use it.
- A reader does not enforce the compression of a type. Getting the payload into memory is the whole requirement, so a stored payload of a type that is normally compressed is read and not rejected.
- A file cannot grow by appending. A new payload moves the table and rewrites the trailer.
- A writer writes to a temporary name in the target directory, flushes, and renames, so a cancelled cook leaves no partial file. The packer does the same.
- Open validates structure only: the magic, the format version, the trailer, the table, and every entry's range, including that two entries do not overlap and that all of them lie inside the data region. It decodes no payload.
- The Asset Type Id and the type version are checked when an entry decodes, against the type the caller asks for. An open therefore needs no table of asset types, so the crate that reads a file does not depend on the registry of processors.
- A rejection names which version failed, because a wrong format version and a wrong type version are two different errors.
- A file whose entry carries a type version other than the version of that type is rejected, so a change to a type requires every file that holds it to be cooked again.
