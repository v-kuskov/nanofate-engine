# Virtual namespace — spec

This spec defines what the virtual namespace does. It validates virtual paths, orders mounts, and sends every read, listing and write to one source. It does not define the source contract, the DCPK pack format, or configuration loading.

## Intent

Game code names each resource by a virtual path. Content can then be layered: a development directory over a shipped pack, and a user directory over both. The game does not know where the bytes live. The namespace selects the source that answers a path and sets the order. That order makes layered content predictable.

## Non-goals

- It does not define how a source stores bytes; the source contract is its own spec.
- It does not define the DCPK pack format.
- It does not define how mounts are loaded from a configuration file.
- It does not delete, rename, or move files.
- It does not create directories as a namespace operation; a write creates them only as a side effect inside a source.
- It does not lock files or coordinate concurrent writers to the same path.
- It does not watch underlying storage for external changes.
- It does not cache file contents; each read reaches a source.

## Requirements

- **R1** — A virtual path MUST be absolute, MUST be at most 1024 bytes, MUST NOT end with a separator, MUST NOT contain an empty component, and MUST contain only lowercase ASCII letters, digits, `.`, `_` and `-` in every component. The root path MUST be accepted. *Check:* `path::tests::accepts_valid_paths`, `path::tests::rejects_invalid_paths`, `path::tests::rejects_long_paths`, `path::tests::accepts_a_path_at_the_length_limit`
- **R2** — A virtual path MUST NOT contain a `.` or `..` component. *Check:* `path::tests::rejects_invalid_paths`
- **R3** — A relative path MUST accept the empty string, MUST use the same component and length rules as a virtual path, and MUST NOT start with a separator. *Check:* `path::tests::relative_paths_reject_every_invalid_shape`, `path::tests::relative_paths_have_a_length_limit`, `path::tests::relative_paths_expose_their_string`
- **R4** — A mount point MUST match a path only at a component boundary: a mount at `/res` MUST NOT cover `/resource`. *Check:* `mount::tests::covering_uses_path_components_not_prefixes`, `mount::mount_points_match_only_at_component_boundaries`
- **R5** — Mounts MUST be searched deepest mount point first, and among equal mount points, highest priority first. *Check:* `mount::tests::covering_orders_by_depth_then_priority`, `mount::a_higher_priority_mount_shadows_a_lower_one`
- **R6** — A read MUST continue to the next covering mount when a mount reports not-found, and MUST stop at the first result that is not not-found. *Check:* `mount::a_higher_priority_mount_shadows_a_lower_one`, `vfs::a_directory_stops_the_fallthrough`, `vfs::source_errors_propagate_through_the_vfs`
- **R7** — Two mounts MUST NOT share the same mount point and priority; the second MUST fail with an already-exists error. *Check:* `mount::tests::insert_and_remove_report_missing_or_duplicate_mounts`, `mount::a_duplicate_mount_point_and_priority_is_rejected`
- **R8** — A mount MUST be rejected with a configuration error when it permits writes and its source does not accept writes. *Check:* `mount::a_writable_mount_requires_a_writable_source`
- **R9** — Removing a mount MUST succeed when a mount has that mount point and priority, and MUST fail with a not-found error otherwise. *Check:* `mount::runtime_unmount_removes_a_mount`
- **R10** — A write MUST be attempted on the highest-precedence covering mount only, and MUST NOT fall through to a lower mount. *Check:* `mount::save_uses_only_the_highest_precedence_mount`
- **R11** — A write MUST fail with a read-only error when the selected mount does not permit writes or its source does not accept writes, and MUST leave the underlying storage unchanged. *Check:* `vfs::save_through_a_read_only_mount_is_rejected`, `mount::save_uses_only_the_highest_precedence_mount`
- **R12** — A write MUST fail with a not-found error when no mount covers the path. *Check:* `vfs::save_overwrites_and_rejects_invalid_targets`
- **R13** — A write MUST fail with an is-a-directory error when the target names a directory, and with a not-a-directory error when the target's parent names a file. *Check:* `vfs::save_overwrites_and_rejects_invalid_targets`, `vfs::save_writes_through_a_writable_mount`
- **R14** — A whole-file read MUST fail with an is-a-directory error when the path names a directory, and with a not-found error when no mount supplies the path. *Check:* `vfs::load_reads_a_file_through_the_mount_table`
- **R15** — A batch read MUST return exactly one result per input path, in input order, and MUST return an empty result for empty input. *Check:* `vfs::load_many_keeps_the_input_order`
- **R16** — A metadata result MUST be either a file with its byte length or a directory, and MUST NOT be able to report neither or both. *Check:* `vfs::metadata_and_exists_report_files_and_directories`
- **R17** — An existence query MUST report false only for a not-found result and MUST propagate every other error. *Check:* `vfs::metadata_and_exists_report_files_and_directories`, `vfs::source_errors_propagate_through_the_vfs`
- **R18** — A directory listing MUST merge the entries of every covering mount, MUST contain each name once, MUST be sorted by name, and MUST take an entry's kind from the highest-precedence mount that reports the name. *Check:* `vfs::read_dir_lists_a_directory_and_rejects_files`, `vfs::read_dir_merges_mounts_at_the_same_point`, `vfs::read_dir_takes_the_entry_kind_from_the_highest_mount`
- **R19** — A directory listing MUST fail with a not-a-directory error when a higher-precedence covering mount reports a file at the listed path and a lower one reports a directory there. *Check:* `vfs::read_dir_rejects_a_directory_that_a_mount_shadows_with_a_file`
- **R20** — A directory listing MUST fail with a not-found error when no covering mount reports a directory at the path and no mount point lies below that path. *Check:* `vfs::read_dir_lists_a_directory_and_rejects_files`, `mount::mount_points_appear_in_directory_listings`
- **R21** — Every mount point MUST appear as a directory entry in the listing of its parent path. *Check:* `mount::mount_points_appear_in_directory_listings`, `mount::nested_mount_points_appear_in_the_parent_listing`
- **R22** — Opening a path MUST fail with an is-a-directory error when it names a directory and with a not-found error when no mount supplies it. *Check:* `vfs::open_rejects_directories`
- **R23** — An open file MUST keep the length it reported at open and MUST keep serving reads after its mount is removed. *Check:* `mount::an_open_file_survives_unmount`
- **R24** — A sequential read from an open file MUST return at most 262144 bytes per chunk, MUST return every byte exactly once in order, and MUST return no chunk once the cursor reaches the length. *Check:* `vfs::open_reads_chunks_and_ranges`, `vfs::an_empty_file_has_no_chunks`
- **R25** — A sequential read MUST fail with a short-read error when the source returns a number of bytes other than the one the chunk requires, and MUST NOT advance the cursor in that case. *Check:* `vfs::a_short_read_is_an_error`
- **R26** — A range read MUST NOT move the cursor, MUST accept an empty range, MUST fail with an out-of-range error when the start is after the end or the end is past the length, and MUST fail with a short-read error when the source returns a number of bytes other than the one the range requires. *Check:* `vfs::open_reads_chunks_and_ranges`, `vfs::a_short_read_is_an_error`
- **R27** — A mount change MUST NOT be lost when two threads change the mount table concurrently. *Check:* `mount::concurrent_mounts_do_not_lose_updates`
- **R28** — A namespace query MUST run its storage work on the executor supplied when the namespace was created, and MUST NOT run it on the calling thread. *Check:* `vfs::every_read_reaches_its_source_on_a_worker_thread`
- **R29** — A panic raised inside a source MUST reach the awaiting caller as a panic, and MUST NOT stop the executor that ran it. *Check:* `vfs::a_panicking_source_reaches_the_caller_and_the_executor_survives`, `a_task_panic_reaches_the_awaiter_and_the_worker_survives` in the executor crate

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | path `/res/a` | validate | accepted |
| AC2 | R1 | path `/res/` | validate | rejected with the trailing-separator reason |
| AC3 | R1 | path of 1025 bytes | validate | rejected with the too-long reason |
| AC4 | R2 | path `/a/../b` | validate | rejected with the parent-component reason |
| AC5 | R3 | relative path `/a` | validate | rejected with the absolute reason |
| AC6 | R4 | mounts at `/res` and `/` | existence query on `/resource/a.txt` | false |
| AC7 | R5 | mounts at `/res` priority 0 and priority 10, both holding `a.txt` | whole-file read of `/res/a.txt` | bytes from the priority 10 mount |
| AC8 | R6 | priority 10 mount lacks the path, priority 0 mount has it | whole-file read | bytes from the priority 0 mount |
| AC9 | R6 | priority 10 mount reports an IO error | whole-file read | that IO error, no fall-through |
| AC10 | R10 | pack at `/res` priority 10, writable directory at `/res` priority 0 | write `/res/a.txt` | read-only error, directory unchanged |
| AC11 | R18 | priority 10 holds `a/b`, priority 0 holds file `a` | list `/res/a` | one entry `b`, directory |
| AC12 | R19 | priority 10 holds file `a`, priority 0 holds `a/b` | list `/res/a` | not-a-directory error |
| AC13 | R21 | mount at `/res/deep` | list `/res` | entry `deep`, directory |
| AC14 | R24 | file of 600000 bytes | read chunks until none | more than one chunk, no chunk over 262144 bytes, concatenation equals the file |
| AC15 | R25, R26 | source reports length 4 but returns 1 byte per range read | a sequential read and a range read of 0..4 | short-read error for each |
| AC16 | R26 | file of 600000 bytes | range read of 0..600001 | out-of-range error |
| AC17 | R29 | a source that panics | whole-file read | the caller panics; the executor keeps running and serves later reads |
| AC18 | R26 | source reports length 4 but returns 5 bytes per range read | range read of 0..4 | short-read error |
| AC19 | R28 | a source that records the thread of every call | a whole-file read, a metadata query, an existence query, a listing, an open, a range read and a chunk read | every recorded thread differs from the caller |

## Open decisions

- `[NEEDS CLARIFICATION]` — A batch read starts one blocking task per input path with no upper bound. Is a bound on paths per batch required, or must the caller split large batches? Owner: VFS. Blocks: R15.

## Verification

- `cargo test -p vfs --lib path::tests` — R1, R2, R3, AC1–AC5
- `cargo test -p vfs --lib mount::tests` — R4, R5, R7, AC6
- `cargo test -p vfs --test mount` — R4, R5, R6, R7, R8, R9, R10, R11, R21, R23, R27, AC6–AC10, AC13
- `cargo test -p vfs --test vfs` — R6, R11–R26, R28, R29, AC9, AC11, AC12, AC14–AC19
- `cargo test -p async-pool` — R29, AC17
- `cargo clippy --workspace --all-targets -- -D warnings`
