# The Gpu profiler: Sessions, Samples and the report

This model states what the Gpu profiler in `crates/backend` guarantees: a Frame never allocates
while it measures a Zone, a Sample always belongs to the Zone and the Profiler that opened it,
and the user reads every Sample the Gpu finished.

A recording measures Zones in a Session, which is one query pool of 64 timestamps. The Session
belongs to no Profiler: every entry of the pool names the Profiler and the Zone that opened it, so
one recording measures Zones of several Profilers in one Session. A recording takes another Session
when one fills, and the Device reads the Sessions a Submission handed to it at the frame border
without waiting.

## The states

The model holds two Profilers, two Frames and two Sessions, so two recordings can run at the same
time and compete for the pool.

| Variable | The code | The model |
| --- | --- | --- |
| `rec` | one `GraphicsDevice::frame` or `submit` call | idle, recording, submitted or drained |
| `chain` | the Session indices a `Resolver` holds | the Sessions one recording holds |
| `resume` | `Resolver::session_current` | the Session the recording fills |
| `phase` | the free list and the submitted list of `SessionPool` | free, recording or submitted |
| `written` | `Session::written` | the number of entries the recording wrote |
| `slot` | `Session::entries` | the Profiler and the Zone of each entry |
| `ready` | `get_query_pool_results` returning `NOT_READY` | the Gpu finished the timestamps |
| `opened` | `Resolver::profile` calls | the Zone openings of each Profiler |
| `delivered` | `ProfilerInner::push` | the Samples a border read |
| `reported` | `GraphicsDevice::profiler_report` | the Samples the user has seen |
| `budget` | the number of recordings left | the recordings the model may start |

The chart draws these states: "Idle", "Recording a Zone", "Waiting for the Gpu", "Measured,
waiting for the drain", "Read, waiting for the report" and "Reported".

## The rules

- `NoAliasing`: no two recordings ever hold the same Session.
- `NoResetWhileUnread`: a Session returns to the free list only after a border read
  everything it measured.
- `EntryWasOpened`: every entry names a Zone that a recording opened for that Profiler.
- `NoOverCount`: no Zone receives more Samples than were opened for it.
- `ReportedNeverLeads`: the user never sees a Sample that no border read.
- `NoMixup`: a reported Sample is always one that was opened for that same Zone.
- `NoLostSample`: every submitted Session returns to the free list.
- `DrainAtNextBorder`: a Session the Gpu finished is read at the next frame border, not later.
- `UserSeesReport`: every Sample a border read reaches the report.

`NoOverCount` and `NoMixup` are two rules and not one. `NoOverCount` catches a border that
credits one entry twice, and `NoMixup` catches a report that hands one Profiler the Samples of
another. `ReportedNeverLeads` is the third: it catches a report that invents a Sample no border
read. Together they are the "we measured one thing and reported another" failure.

`DrainAtNextBorder` is the delay bound. A border reads every Session the Gpu finished, so a
Sample waits one border at most, and a Session the Gpu still writes stays in the pool for the next
one.

## Non-vacuity

A rule that always holds proves little, so each refutable rule was refuted by a copy of
`ProfilerSessions.tla` with one thing broken. Each copy was run once and then deleted. The copies
were throwaway, and this directory does not keep them.

| The copy broke | The rule it refuted, with the shortest path |
| --- | --- |
| `border-mixup`: `Border` credits every non-empty entry to every Profiler and Zone instead of to the pair the entry names | `NoOverCount` in 5 steps, `NoMixup` in 6: open two Zones, submit, the Gpu finishes, the border reads |
| `reserve-busy`: `Reserve` loses its `phase[s] = "free"` guard, so a recording takes a Session another recording holds | `NoAliasing` in 2 steps, `NoResetWhileUnread` in 6: two recordings take the same Session |
| `report-crosses`: `Report` hands every other Profiler the Samples of the one it reads | `ReportedNeverLeads` and `NoMixup` in 6 steps: open two Zones of two Profilers, submit, the Gpu finishes, the border reads, the report runs |

`NoLostSample`, `DrainAtNextBorder` and `UserSeesReport` are liveness rules, and they fail
with the fairness of the model rather than with a path. No copy reaches them without also breaking
one of the safety rules above, because a border that does not read a finished Session also breaks
`NoAliasing` on the next recording that takes it.

## What the model leaves out

- The allocation. That the record path allocates nothing is a property of the Rust code, and
  `crates/backend-test/src/tests/profiler.rs` checks it with a counting allocator. TLC proves the
  protocol, not the allocator.
- The timestamps themselves. The model counts Samples, so a duration taken from the wrong query
  pair shows up as a Sample credited to a Zone that never opened, which `NoOverCount` catches at
  that abstraction and cannot see below.
- The Frame budget. The pool holds sixteen Sessions of 32 Zone instances, which is twice the 256
  Zone instances one Frame measures. The model fixes two Sessions, so it proves the protocol at any
  pool size and not the number 256.
- The Tracy spans. A reconnect drops the spans of a recording as a whole, which is one generation
  counter and no state of this model.

## How to run it

Run from the repo root, on native Windows. `--out` must be a directory that does not exist yet.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts docs/tla/backend/profiler-sessions/ProfilerSessions.tla --config docs/tla/backend/profiler-sessions/ProfilerSessions.cfg --view docs/tla/backend/profiler-sessions/ProfilerSessions.view.mjs --out <FRESH DIR>

| Config | States | Steps | Chart |
| --- | --- | --- | --- |
| `ProfilerSessions.cfg` | 1,587 | above the chart budget, so no chart | two recordings compete for two Sessions |
| `ProfilerSessionsLifecycle.cfg` | 10 | 14 | one Zone from recording to report |
| `ProfilerSessionsChunk.cfg` | 73 | 132 | one recording crosses a chunk boundary |

TLC reaches every rule on all three configs.
