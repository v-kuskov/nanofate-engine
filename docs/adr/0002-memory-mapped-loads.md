# A VFS load returns memory-mapped bytes

The VFS loads a file without a copy. A Directory Source opens the file and maps it, and the bytes it returns own the mapping. A Pack Source maps the pack once at open, and an Entry is a slice of that one mapping. The alternative was to read each file into a new buffer. We rejected it to keep large payloads out of the heap and to keep a pack at one mapping. Three rules follow from the mapping. This record documents them. The code does not enforce them.

## Consequences

- A live load blocks a direct write to the same file on Windows. The write fails with the mapped-file error, os error 1224. A load of a zero-length file maps nothing, so it blocks no write.
- A save writes a temporary file in the target directory, flushes it to the disk, and renames it over the target. A rename replaces the directory entry, so a save succeeds while a load of the same file is live.
- A live load keeps the bytes it started with. A later save changes what the next load returns, not what an earlier load holds.
- No lock, no count, and no check tracks a live load. A caller that opens the file itself meets the mapped-file error on Windows, and the error names no load.
