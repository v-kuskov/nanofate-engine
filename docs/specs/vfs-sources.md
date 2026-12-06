# VFS sources — spec

This spec defines a source: a read target that can also accept writes, addressed by a path relative to a mount point. It does not define the mount table, the namespace resolution order, or the pack file format.

## Intent

The namespace orders mounts but knows nothing about storage. Three storage kinds exist: a physical directory, an in-memory map, and a memory-mapped pack. Each one must answer the same questions with the same meanings. A mount can then be replaced without a change to what the game sees. The contract makes that substitution safe.

## Non-goals

- It does not order mounts or resolve which source answers a path.
- It does not define the DCPK pack format.
- It does not define how a source is created from a configuration file.
- It does not provide file deletion, renaming, moving, or an explicit directory creation operation.
- It does not provide file locking, append, or streaming writes; a write replaces the whole file.
- It does not preserve file timestamps, permissions, or ownership.
- It does not cache file contents between calls.

## Requirements

- **R1** — A source MUST report either a file with its byte length or a directory for a path that exists, and MUST NOT be able to report neither or both. *Check:* `sources::memory_source_reads_files_and_directories`, `sources::dir_source_reads_files_and_directories`
- **R2** — A source MUST report not-found for a path that does not exist. *Check:* `sources::memory_source_reports_missing_and_wrong_kind_paths`, `sources::dir_source_reads_files_and_directories`
- **R3** — A range read MUST return exactly the requested number of bytes, or fail; an empty range MUST return no bytes. *Check:* `sources::memory_source_reads_files_and_directories`, `sources::dir_source_reads_files_and_directories`, `pack::pack_round_trip_reads_exactly`
- **R4** — A range read MUST fail with an out-of-range error when the start is after the end or the end is past the length. *Check:* `sources::memory_source_reports_missing_and_wrong_kind_paths`, `sources::dir_source_reads_files_and_directories`, `pack::package_source_metadata_and_directory_errors`
- **R5** — A whole-file read MUST fail with an is-a-directory error when the path names a directory, and with a not-found error when the path does not exist. *Check:* `sources::memory_source_reports_missing_and_wrong_kind_paths`, `sources::dir_source_reads_files_and_directories`, `pack::package_source_metadata_and_directory_errors`
- **R6** — A listing MUST fail with a not-a-directory error when the path names a file and with a not-found error when the path does not exist. *Check:* `sources::memory_source_reports_missing_and_wrong_kind_paths`, `sources::dir_source_reads_files_and_directories`, `pack::package_source_metadata_and_directory_errors`
- **R7** — A source that does not accept writes MUST NOT accept a write. *Check:* `mount::a_writable_mount_requires_a_writable_source`
- **R8** — An in-memory source MUST treat a path as a directory when a stored path continues below it, and MUST create those directories implicitly on write. *Check:* `sources::memory_source_reads_files_and_directories`, `vfs::save_writes_through_a_writable_mount`
- **R9** — An in-memory source MUST replace the contents of an existing file on a repeated write to the same path. *Check:* `sources::memory_source_rejects_invalid_writes`
- **R10** — An in-memory source MUST fail a write with an is-a-directory error when the path is the mount root or names a directory, and with a not-a-directory error when any component above the path names a file. *Check:* `sources::memory_source_rejects_invalid_writes`, `vfs::save_overwrites_and_rejects_invalid_targets`
- **R11** — An in-memory source MUST stay consistent under concurrent reads and writes: a concurrent read MUST return a whole stored value, never a partial one, and a path MUST NOT hold a file and a stored path below it at the same time. *Check:* `sources::memory_source_survives_concurrent_reads_and_writes`, `sources::memory_source_keeps_the_tree_consistent_under_conflicting_writes`
- **R12** — A directory source MUST resolve its root when it is opened and MUST fail with a not-a-directory error when the root is not a directory. *Check:* `sources::dir_source_requires_a_directory`
- **R13** — A directory source MUST reject every path that contains a symbolic link, for metadata, read, write and listing, with an invalid-path error whose reason is a symbolic link. *Check:* `sources::dir_source_rejects_symlinks` (Unix only; the cited test does not exercise a metadata query)
- **R14** — A directory source listing MUST fail with an invalid-path error whose reason is an invalid byte when an entry name is not UTF-8 or is not a valid path component. *Check:* `sources::dir_source_rejects_names_that_are_not_virtual_paths`, `sources::dir_source_rejects_non_utf8_names` (Unix only)
- **R15** — A directory source MUST fail with a not-a-directory error for metadata, read and listing when a component of the path names a file. *Check:* `sources::dir_source_reads_through_a_file_are_not_a_directory`
- **R16** — A directory source write MUST create the missing parent directories. *Check:* `sources::dir_source_writes_files_and_creates_parents`
- **R17** — A directory source write MUST replace an existing file in one rename, MUST NOT remove the target first, and MUST leave no other file behind: after the write the listing MUST contain only the written name. *Check:* `sources::dir_source_write_leaves_no_temporary_file`, `sources::dir_source_writes_files_and_creates_parents`
- **R18** — A directory source write MUST fail with an is-a-directory error for the mount root and for a directory target, and with a not-a-directory error when a component above the target names a file. *Check:* `sources::dir_source_writes_files_and_creates_parents`
- **R19** — A source error other than not-found MUST reach the caller unchanged. *Check:* `vfs::source_errors_propagate_through_the_vfs`, `vfs::range_errors_propagate_through_an_open_file`, `vfs::directory_errors_propagate_through_the_vfs`, `vfs::save_errors_propagate_from_the_source`
- **R20** — A pack source MUST NOT accept writes. *Check:* `mount::a_writable_mount_requires_a_writable_source`
- **R21** — A directory source MAY be created for a root that does not exist yet. Until a write creates it, every read of that source MUST report not-found. The first write MUST create the root.

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | in-memory source holding `a/b.txt` | metadata of `a` | directory |
| AC2 | R1 | directory source whose root holds `a.txt` of 6 bytes | metadata of `a.txt` | file, length 6 |
| AC3 | R2 | in-memory source holding `a/b.txt` | metadata of `missing` | not-found error |
| AC4 | R3 | in-memory source holding `a/b.txt` = `abc` | range read 1..2 | `b` |
| AC5 | R4 | directory source holding `a.txt` of 6 bytes | range read 4..1 | out-of-range error |
| AC6 | R5 | pack holding `dir/b.txt` | whole-file read of `dir` | is-a-directory error |
| AC7 | R6 | directory source holding `a.txt` | list `a.txt` | not-a-directory error |
| AC8 | R9 | in-memory file `a` holds `old` | write `a` with `new`, then read `a` | `new` |
| AC9 | R10 | in-memory file `a` holds `old` | write `a/b` and `a/b/c` | not-a-directory error for each |
| AC10 | R12 | path of a regular file | open a directory source on it | not-a-directory error |
| AC11 | R13 | directory holding a symbolic link to an outside file | read that name | invalid-path error, symbolic-link reason |
| AC12 | R14 | directory holding `UPPER.txt` | list the root | invalid-path error, invalid-byte reason |
| AC13 | R15 | directory holding `a.txt` | metadata of `a.txt/child` | not-a-directory error |
| AC14 | R16 | empty directory source | write `new/deep/file.txt` | accepted, file present on disk |
| AC15 | R17 | empty directory source | write `a.txt`, then list the root | exactly one entry, `a.txt` |
| AC16 | R18 | directory source holding directory `sub` | write `sub` | is-a-directory error |
| AC17 | R20 | pack source | mark the mount writable | configuration error |
| AC18 | R4 | directory source holding `a.txt` of 6 bytes | range read 0..7 | out-of-range error |
| AC19 | R11 | two threads writing `a` and `a/b` | both finish | `a` is a file only when `a/b` does not exist |
| AC20 | R21 | a deferred directory source whose root does not exist | metadata of the root, then a write of `deep/a.txt` | not-found error, then the write is accepted and the file reads back |

## Open decisions

- `[NEEDS CLARIFICATION]` — A directory source checks every component for a symbolic link and then opens the path again, so a link swapped in between the check and the use is not detected. Is that window accepted, or must the check and the use be one operation? Owner: VFS. Blocks: R13.

## Verification

- `cargo test -p vfs --test sources` — R1–R6, R8–R21, AC1–AC5, AC7–AC20. The symbolic-link and non-UTF-8 checks are Unix only; on Windows R13 and R14 are unverified.
- `cargo test -p vfs --test vfs` — R8, R10, R19, AC13
- `cargo test -p vfs --test pack` — R3, R4, R5, R6, AC6
- `cargo test -p vfs --test mount` — R7, R20, AC17
- `cargo clippy --workspace --all-targets -- -D warnings`
