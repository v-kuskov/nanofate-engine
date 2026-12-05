# VFS configuration — spec

This spec defines what a configuration file may say and how it becomes mounts. It does not define the mount table rules, the source contract, or the pack format.

## Intent

The content that a build sees is a per-environment decision: a shipped pack in a release, a directory of loose files in development, and a user directory for saves. That decision belongs in a text file that an operator can edit. The game binary then does not need to know the answer. A mistake in the file must fail at startup with a clear error. It must not serve the wrong content.

## Non-goals

- It does not define mount ordering, fall-through, or write routing.
- It does not define the source contract or the pack format.
- It does not hot-reload; the file is read once and mounts are applied once.
- It does not merge several configuration files, and it does not read configuration from the environment.
- It does not let an entry override the source contract, for example by making a pack writable.
- It does not validate that a configured path exists, except for the sources it creates itself.

## Requirements

- **R1** — A configuration MUST be TOML holding a list of mount entries; every entry MUST name a mount point and a source; an unknown key MUST be rejected with a configuration error. *Check:* `config::tests::rejects_unknown_keys`, `config::tests::resolves_relative_sources`
- **R2** — An entry that omits its priority MUST resolve to priority 0, and one that omits writability MUST resolve to not writable. *Check:* `config::tests::defaults_are_priority_zero_and_not_writable`, `config::tests::mounts_resolve_to_usable_sources`
- **R3** — A relative source path MUST resolve against the directory holding the configuration file, and an absolute source path MUST be kept as given. *Check:* `config::tests::resolves_relative_sources`, `config::tests::loads_a_file_and_resolves_paths_against_its_directory`
- **R4** — A missing configuration file MUST fail with an IO error, and text that is not valid TOML MUST fail with a configuration error. *Check:* `config::tests::rejects_invalid_toml_and_missing_files`
- **R5** — An entry that names a pack source and permits writes MUST be rejected with a configuration error. *Check:* `config::tests::rejects_writable_pack`
- **R6** — The project configuration source and the project cache source MUST require the value true and MUST be rejected with a configuration error for any other value. *Check:* `config::tests::rejects_false_project_directory_sources`
- **R7** — Resolving a user-data, project configuration or project cache source MUST create that directory on disk before any mount is used. *Check:* reviewer sign-off
- **R8** — The mounts a configuration resolves to MUST be usable: a configured directory source MUST serve its files through the namespace at its mount point. *Check:* `config::tests::mounts_resolve_to_usable_sources`, `vfs::a_vfs_built_from_configuration_serves_files`
- **R9** — An entry that names a pack file that cannot be opened MUST fail when the mount is built, with an IO error for a missing file and a corrupt-pack error for a damaged one. *Check:* `mount::mount_helpers_reject_missing_paths_and_invalid_points`, `pack::source::tests::open_rejects_every_broken_field`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | an entry with an extra key `unknown = true` | parse | configuration error |
| AC2 | R1 | an entry without a source | parse | configuration error |
| AC3 | R2 | an entry without priority and without writability | resolve mounts | priority 0, not writable |
| AC4 | R3 | configuration at `dir/vfs.toml` with `dir = "assets"` | resolve | source path is `dir/assets` |
| AC5 | R3 | configuration with an absolute source path | resolve | the path is unchanged |
| AC6 | R4 | the text `not toml` | parse | configuration error |
| AC7 | R4 | a path to a file that does not exist | load | IO error |
| AC8 | R5 | a pack source with writability enabled | resolve mounts | configuration error |
| AC9 | R6 | the project configuration source set to false | parse | configuration error |
| AC10 | R8 | configuration mounting `dir = "assets"`, which holds `hello.txt` | build a namespace and read `/res/hello.txt` | `hello` |
| AC11 | R7 | a user-data source | resolve | the data directory exists on disk |
| AC12 | R9 | configuration naming a pack file that does not exist | resolve mounts | IO error |

## Open decisions

- `[NEEDS CLARIFICATION]` — Writability of the `/res` mount point is refused only in a release build; a debug build accepts the same file. Should the rule hold in every build, and should it be expressed as a mount property instead of a hard-coded mount point? Owner: VFS. Blocks: R5.
- `[NEEDS CLARIFICATION]` — A configuration is applied one mount at a time, so when a later entry fails the earlier mounts stay applied. Must applying a configuration be all-or-nothing? Owner: VFS. Blocks: R8.
- `[NEEDS CLARIFICATION]` — Resolving a user-data, configuration or cache source creates a directory in the user profile, and no test covers it because a test would write outside its temporary directory. Must the directory be created at resolve time, or on first write? Owner: VFS. Blocks: R7.

## Verification

- `cargo test -p vfs --lib config::tests` — R1–R6, R8, AC1–AC10
- `cargo test -p vfs --test mount` — R9, AC12
- `cargo test -p vfs --test vfs` — R8, AC10
- `cargo clippy --workspace --all-targets -- -D warnings`
- R7 — reviewer records sign-off in the pull request that each created project directory exists before the first mount is used.
