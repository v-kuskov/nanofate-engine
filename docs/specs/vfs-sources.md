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
- It does not read part of a file. A read returns the whole file.

## Requirements

- **R1** — A source MUST report either a file with its byte length or a directory for a path that exists, and MUST NOT be able to report neither or both. *Check:* `sources::memory_source_reads_files_and_directories`, `sources::dir_source_reads_files_and_directories`
- **R2** — A source MUST report not-found for a path that does not exist. *Check:* `sources::memory_source_reports_missing_and_wrong_kind_paths`, `sources::dir_source_reads_files_and_directories`
- **R3** — A whole-file read MUST return exactly the bytes of the file, MUST fail with an is-a-directory error when the path names a directory, and MUST fail with a not-found error when the path does not exist. *Check:* `sources::memory_source_reports_missing_and_wrong_kind_paths`, `sources::dir_source_reads_files_and_directories`, `pack::package_source_metadata_and_directory_errors`
- **R4** — A listing MUST fail with a not-a-directory error when the path names a file and with a not-found error when the path does not exist. *Check:* `sources::memory_source_reports_missing_and_wrong_kind_paths`, `sources::dir_source_reads_files_and_directories`, `pack::package_source_metadata_and_directory_errors`
- **R5** — A source that does not accept writes MUST NOT accept a write. *Check:* `mount::a_writable_mount_requires_a_writable_source`
- **R6** — An in-memory source MUST treat a path as a directory when a stored path continues below it, and MUST create those directories implicitly on write. *Check:* `sources::memory_source_reads_files_and_directories`, `vfs::save_writes_through_a_writable_mount`
- **R7** — An in-memory source MUST replace the contents of an existing file on a repeated write to the same path. *Check:* `sources::memory_source_rejects_invalid_writes`
- **R8** — An in-memory source MUST fail a write with an is-a-directory error when the path is the mount root or names a directory, and with a not-a-directory error when any component above the path names a file. *Check:* `sources::memory_source_rejects_invalid_writes`, `vfs::save_overwrites_and_rejects_invalid_targets`
- **R9** — An in-memory source MUST stay consistent under concurrent reads and writes: a concurrent read MUST return a whole stored value, never a partial one, and a path MUST NOT hold a file and a stored path below it at the same time. *Check:* `sources::memory_source_survives_concurrent_reads_and_writes`, `sources::memory_source_keeps_the_tree_consistent_under_conflicting_writes`
- **R10** — A directory source MUST resolve its root when it is opened and MUST fail with a not-a-directory error when the root is not a directory. *Check:* `sources::dir_source_requires_a_directory`
- **R11** — A directory source MUST follow symbolic links, in a component and in the root, and MUST treat the target as if it were at the link's place. A write to a path that is a symbolic link MUST replace the link with a regular file and MUST NOT change the link's target. *Check:* `sources::dir_source_follows_symlinks`, `sources::dir_source_replaces_a_symlink_on_write`
- **R12** — A directory source listing MUST fail with an invalid-path error whose reason is an invalid byte when an entry name is not UTF-8 or is not a valid path component. *Check:* `sources::dir_source_rejects_names_that_are_not_virtual_paths`, `sources::dir_source_rejects_non_utf8_names`
- **R13** — A directory source MUST fail with a not-a-directory error for metadata, read and listing when a component of the path names a file. *Check:* `sources::dir_source_reads_through_a_file_are_not_a_directory`
- **R14** — A directory source write MUST create the missing parent directories. *Check:* `sources::dir_source_writes_files_and_creates_parents`
- **R15** — A directory source write MUST replace an existing file in one rename, MUST NOT remove the target first, and MUST leave no other file behind: after the write the listing MUST contain only the written name. *Check:* `sources::dir_source_write_leaves_no_temporary_file`, `sources::dir_source_writes_files_and_creates_parents`
- **R16** — A directory source write MUST fail with an is-a-directory error for the mount root and for a directory target, and with a not-a-directory error when a component above the target names a file. *Check:* `sources::dir_source_writes_files_and_creates_parents`
- **R17** — A source error other than not-found MUST reach the caller unchanged. *Check:* `vfs::source_errors_propagate_through_the_vfs`, `vfs::directory_errors_propagate_through_the_vfs`, `vfs::save_errors_propagate_from_the_source`
- **R18** — A pack source MUST NOT accept writes. *Check:* `mount::a_writable_mount_requires_a_writable_source`
- **R19** — A directory source MAY be created for a root that does not exist yet. Until a write creates it, every read of that source MUST report not-found. The first write MUST create the root. *Check:* `sources::dir_source_creates_its_root_on_the_first_write`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | in-memory source holding `a/b.txt` | metadata of `a` | directory |
| AC2 | R1 | directory source whose root holds `a.txt` of 6 bytes | metadata of `a.txt` | file, length 6 |
| AC3 | R2 | in-memory source holding `a/b.txt` | metadata of `missing` | not-found error |
| AC4 | R3 | in-memory source holding `a/b.txt` = `abc` | whole-file read of `a/b.txt` | `abc` |
| AC5 | R3 | directory source whose root holds `a.txt` of 6 bytes | whole-file read of `a.txt` | 6 bytes |
| AC6 | R3 | pack holding `dir/b.txt` | whole-file read of `dir` | is-a-directory error |
| AC7 | R4 | directory source holding `a.txt` | list `a.txt` | not-a-directory error |
| AC8 | R7 | in-memory file `a` holds `old` | write `a` with `new`, then read `a` | `new` |
| AC9 | R8 | in-memory file `a` holds `old` | write `a/b` and `a/b/c` | not-a-directory error for each |
| AC10 | R10 | path of a regular file | open a directory source on it | not-a-directory error |
| AC11 | R11 | directory holding a symbolic link to a directory outside the root, which holds `x.txt` | read that name | the target's bytes |
| AC12 | R12 | directory holding `UPPER.txt` | list the root | invalid-path error, invalid-byte reason |
| AC13 | R13 | directory holding `a.txt` | metadata of `a.txt/child` | not-a-directory error |
| AC14 | R14 | empty directory source | write `new/deep/file.txt` | accepted, file present on disk |
| AC15 | R15 | empty directory source | write `a.txt`, then list the root | exactly one entry, `a.txt` |
| AC16 | R16 | directory source holding directory `sub` | write `sub` | is-a-directory error |
| AC17 | R18 | pack source | mark the mount writable | configuration error |
| AC18 | R19 | a deferred directory source whose root does not exist | metadata of the root, then a write of `deep/a.txt` | not-found error, then the write is accepted and the file reads back |

## Open decisions

None.

## Verification

- `cargo test -p vfs --test sources` — R1–R4, R6–R16, R19, AC1–AC9, AC11–AC18. The symbolic-link and non-UTF-8 checks are Unix only; on Windows R11 and R12 are unverified.
- `cargo test -p vfs --test vfs` — R6, R8, R17, AC13
- `cargo test -p vfs --test pack` — R3, R4, AC6
- `cargo test -p vfs --test mount` — R5, R18, AC17
- `cargo clippy --workspace --all-targets -- -D warnings`
