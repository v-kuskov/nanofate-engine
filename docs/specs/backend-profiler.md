# Profiler — spec

This spec defines what a Profiler measures: the named Zones of one recording, the Samples they keep over a window, the statistics a report gives, the Labels it marks, and the reports a Tracy build adds. It does not define the Gpu, the recording, or the Frame that carries the measured work.

## Intent

A game needs to know where its Gpu time goes without stalling to ask. A wait for the Gpu at a read would put the host behind the frame loop, and a wait at the timing call would stop the recording behind a query. The Profiler splits measurement from reading: it timestamps spans into queries it owns, ships a completion signal with the Submission, and hands back whatever the Gpu already finished. The caller then reads once per window of Frames and gets statistics instead of raw numbers.

## Non-goals

- It does not define the Vulkan Instance, Physical Gpu discovery, Limits, or how debug reporting is requested.
- It does not define the Gpu, the Gpu Queues, or which role each Gpu Queue serves.
- It does not define Frames, the Frame border, or Deferred Destruction; it only hands its own resources to them.
- It does not define buffers, Images, Formats, or the Resource Table.
- It does not define Samplers or Sampler Declarations.
- It does not define Sync, Sync Points, or Pipeline Stages.
- It does not define Command Buffers, their recording, or what a Submission declares.
- It does not define copies, Barriers, or which access a Barrier moves between.
- It does not define compute, raster, or mesh work.
- It does not define Acceleration Structures, Builds, Compaction, or Traces.
- It does not define the Swapchain or presentation.
- It does not time host work, allocate Gpu memory for the caller, or choose a window for the game.
- It does not define how the Tracy client is built, configured, or viewed.

## Requirements

- **R1** — A Profiler declaration MUST panic with "a window holds at least one Sample" for a window of zero Samples, with "a recording measures at least one Zone" when it asks for zero Zones, and with "a Profiler keeps at least one session" for zero sessions. *Check:* `cargo run -p backend-test -- --only profiler_decl_panics`
- **R2** — A Zone name MUST be interned per Profiler: the same name MUST return the same Zone handle, and two different names MUST return two different Zone handles. *Check:* `cargo run -p backend-test -- --only profiler_zone_names_are_interned`
- **R3** — Opening a Zone whose handle was declared by another Profiler MUST panic with "the Zone handle belongs to another Profiler". *Check:* `cargo run -p backend-test -- --only profiler_zone_from_another_profiler_panics`
- **R4** — Opening a Zone MUST record a begin timestamp and closing it MUST record an end timestamp, both after the work the recording holds at that moment, so the Sample of a Zone holds the span it covered. *Check:* `cargo run -p backend-test -- --only profiler_measures_zone`
- **R5** — A Zone still open when its recording ends MUST close at that moment, so the recording produces one Sample for it. *Check:* `cargo run -p backend-test -- --only profiler_leaked_scope_closes_at_submit`
- **R6** — A recording dropped without a Submission MUST produce no Sample for any of its Zones. *Check:* `cargo run -p backend-test -- --only profiler_abandoned_recording_is_not_measured`
- **R7** — A submitted recording MUST add exactly one Sample per Zone it measured, and that Sample MUST be the sum of every span the Zone covered in that recording. *Check:* `cargo run -p backend-test -- --only profiler_measures_zone`, `cargo run -p backend-test -- --only profiler_repeated_zone_sums_one_sample`
- **R8** — A Sample MUST become readable only after the Gpu reached the completion signal the Profiler added to that Submission. *Check:* `cargo run -p backend-test -- --only profiler_measures_zone`
- **R9** — A Sample Window MUST keep at most the declared number of Samples per Zone and MUST discard the oldest Sample when a new one arrives, so a window of 2 MUST hold 2 Samples after 5 recordings. *Check:* `cargo run -p backend-test -- --only profiler_window_bounds_samples`
- **R10** — A report MUST NOT wait on the Gpu: it MUST query each session's completion signal and query results once with no wait, so it returns the Samples the Gpu already wrote and MAY hold fewer Samples than the window or no Zone at all. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R11** — A session MUST become free again only when the Profiler next polls after the Gpu reached that session's completion signal, so a finished recording is measured even when no report reads it; a recording that finds no free session MUST NOT be measured and every Zone opened in it MUST do nothing; a Zone opening beyond the room the declaration gives MUST NOT be measured; and the report MUST count both events since the Profiler was created; a recording dropped without being submitted MUST return its Session at once, so an abandoned recording MUST NOT cost the Profiler a Session. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R12** — A report MUST list only the Zones with at least one Sample, in the order the Zones were declared, and an empty list MUST NOT be an error. *Check:* `cargo run -p backend-test -- --only profiler_statistics_are_consistent`, `cargo run -p backend-test -- --only profiler_reports_nothing_before_work`
- **R13** — A Zone's statistics MUST carry its handle, the name it was declared with, its Sample count, the shortest, first quartile, median, third quartile and longest Sample, and the mean, with min ≤ q1 ≤ median ≤ q3 ≤ max and min ≤ mean ≤ max. *Check:* `cargo run -p backend-test -- --only profiler_measures_zone`, `cargo run -p backend-test -- --only profiler_statistics_are_consistent`
- **R14** — A Sample duration MUST be the difference of its two timestamps masked to the timestamp valid bits of the Main Queue and scaled by the Gpu's timestamp period. *Check:* reviewer reads `crates/backend/src/vulkan/profiler.rs` and records sign-off in the PR.
- **R15** — Several Profilers MUST each measure their own Zones inside one recording, so two Profilers opened on one Gpu report one Zone each from the same recording. *Check:* `cargo run -p backend-test -- --only profiler_multiple_profilers_in_one_recording`
- **R16** — A Zone MUST be measured on whichever Gpu Queue the recording is submitted to, the Transfer Queue included, because the completion signal travels with that Submission. *Check:* `cargo run -p backend-test -- --only profiler_measures_transfer_queue`
- **R17** — A Label MUST NOT change the work the recording runs. *Check:* `cargo run -p backend-test -- --only profiler_label_marks_without_a_profiler`
- **R18** — With debug reporting, a Label name holding a nul byte MUST panic with "a Label name has no nul byte". *Check:* reviewer reads `crates/backend/src/vulkan/api/mod.rs` and records sign-off in the PR.
- **R19** — With debug reporting, a Label MUST open a named region when it is created and close it when it drops, and a caller that drops Labels in the reverse order MUST get nested regions. *Check:* reviewer reads `crates/backend/src/vulkan/profiler.rs` and records sign-off in the PR.
- **R20** — Without the Tracy build, every Tracy call in the Profiler and at the Frame border MUST be a no-op that starts no client. *Check:* reviewer reads `crates/backend/src/vulkan/tracy/` and records sign-off in the PR.
- **R21** — With the Tracy build, the client MUST start at most once when the caller asks for it, and one Frame Mark MUST be reported each time a Frame ends. *Check:* reviewer reads `crates/backend/src/vulkan/tracy/enabled.rs` and `crates/backend/src/vulkan/device.rs` and records sign-off in the PR.
- **R22** — With the Tracy build and a connected client, a measured Zone MUST be reported with its begin and end timestamps. *Check:* reviewer reads `crates/backend/src/vulkan/profiler.rs` and `crates/backend/src/vulkan/tracy/enabled.rs` and records sign-off in the PR.
- **R23** — A destroyed Profiler MUST hand its timestamp queries and completion signals to Deferred Destruction instead of destroying them. *Check:* reviewer reads `crates/backend/src/vulkan/profiler.rs` and records sign-off in the PR.

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a declaration with a window of 0 Samples | build the declaration | panic whose message contains "a window holds at least one Sample" |
| AC2 | R1 | a declaration with room for 0 Zones | build the declaration | panic whose message contains "a recording measures at least one Zone" |
| AC3 | R1 | a declaration with 0 sessions | build the declaration | panic whose message contains "a Profiler keeps at least one session" |
| AC4 | R2 | one Profiler | name "copy" twice | the same Zone handle both times |
| AC5 | R2 | one Profiler | name "copy", then "other" | two different Zone handles |
| AC6 | R3 | two Profilers and a Zone declared by the first | open that Zone through the second | panic whose message contains "the Zone handle belongs to another Profiler" |
| AC7 | R4 | a recording that opens one Zone around a 256 KiB copy | end and submit the recording | that Zone holds 1 Sample |
| AC8 | R5 | a recording whose open Zone was leaked, then ended and submitted | read a report | that Zone holds 1 Sample |
| AC9 | R6 | a Command Buffer opened, a Zone opened, and the recording dropped without a Submission | read a report | the report holds no Sample for that Zone |
| AC10 | R7 | a window of 8 Samples and 4 submitted recordings, each opening one Zone around a 256 KiB copy | read a report | that Zone holds 4 Samples |
| AC11 | R7 | one recording that opens the same Zone twice, around two copies separated by a Barrier | read a report | that Zone holds 1 Sample |
| AC12 | R8 | a recording whose completion signal the Gpu has not reached | read a report | that Zone holds no Sample yet |
| AC13 | R9 | a window of 2 Samples and 5 submitted recordings of one Zone | read a report | that Zone holds 2 Samples |
| AC14 | R10 | a recording the Gpu has not finished | read a report | the report returns without waiting, and that Zone holds no Sample |
| AC15 | R11 | a Profiler whose declared sessions are all held by recordings whose completion signal the Gpu has not reached | open one more Zone in a new recording | that Zone holds no Sample, and the count of recordings that found no free session rose by one |
| AC16 | R11 | a Profiler with room for 2 Zone openings | open a third Zone in the same recording | the third Zone holds no Sample, and the count of Zone openings that did not fit rose by one |
| AC17 | R12 | one Profiler with a declared Zone and no recording submitted | read a report | the Zone list is empty, no error |
| AC18 | R12, R13 | a window of 8 Samples and Zones "small" then "large", 3 recordings opening both | read a report | names in the order ["small", "large"], each with 3 Samples, every row carrying its handle and its declared name, and min ≤ q1 ≤ median ≤ q3 ≤ max and min ≤ mean ≤ max |
| AC19 | R14 | a recording whose two timestamps are two known ticks | read a report | the Sample duration is the difference masked to the timestamp valid bits and scaled by the timestamp period |
| AC20 | R15 | two Profilers on one Gpu | one recording opens one Zone of each | each report holds exactly 1 Zone |
| AC21 | R16 | a Zone around a 256 KiB copy on two 256 KiB Buffers | submit the recording on the Transfer Queue | that Zone holds 1 Sample |
| AC22 | R17 | a Gpu opened without a Profiler | record a Label and a 256 KiB copy | the download Buffer holds every source byte |
| AC23 | R18 | a Gpu opened with debug reporting | label the recording with a name holding a nul byte | panic whose message contains "a Label name has no nul byte" |
| AC24 | R19 | a Gpu opened with debug reporting | open Labels "a" then "b", then drop "b" then "a" | the debugger shows "b" nested inside "a" |
| AC25 | R20 | a backend built without the Tracy build | open a Profiler, measure a Zone, and read a report | every Tracy call is a no-op and no client starts |
| AC26 | R21 | a backend built with the Tracy build | ask to start the client twice, then end two Frames | the client starts once and two Frame Marks are reported |
| AC27 | R22 | a backend built with the Tracy build and a connected client | measure one Zone in one recording | Tracy receives that Zone's begin and end timestamps |
| AC28 | R23 | a Profiler that measured submitted work | destroy it, then end a Frame | its timestamp queries and completion signals reach Deferred Destruction, and no destroy happens before that Frame ends |

## Open decisions

- `[NEEDS CLARIFICATION]` — These behaviors are unverified: the defaults of a declaration, a window of 120 Samples with room for 64 Zone openings and 16 sessions, which no getter reports; the error paths of opening a Profiler, a Gpu with zero timestamp valid bits and a query pool or completion signal that cannot be created; a Label recorded when the Vulkan Instance was not opened with debug reporting, which does nothing; a Profiler whose query ids exceed what Tracy addresses, which reports no Zone to Tracy and logs one warning; and the no-wait read of R10 with the session recycling and counters of R11. Owner: backend maintainer. Blocks: R10, R11, AC14, AC15, AC16.

## Verification

- `cargo run -p backend-test -- --group profiler` — R1, R2, R3, R4, R5, R6, R7, R8, R9, R12, R13, R15, R16, R17, AC1–AC13, AC17, AC18, AC20–AC22
- `cargo run -p backend-test -- --only profiler_decl_panics` — R1, AC1, AC2, AC3
- `cargo run -p backend-test -- --only profiler_window_bounds_samples` — R9, AC13
- `cargo run -p backend-test -- --only profiler_leaked_scope_closes_at_submit` — R5, AC8
- `cargo run -p backend-test -- --only profiler_abandoned_recording_is_not_measured` — R6, AC9
- `cargo run -p backend-test -- --only profiler_zone_from_another_profiler_panics` — R3, AC6
- R10, R11, R14, R18, R19, R20, R21, R22, R23 and AC14–AC16, AC19, AC23–AC28 — reviewer reads `crates/backend/src/vulkan/profiler.rs`, `crates/backend/src/vulkan/tracy/`, `crates/backend/src/vulkan/api/mod.rs`, and `crates/backend/src/vulkan/device.rs` and records sign-off in the PR.
