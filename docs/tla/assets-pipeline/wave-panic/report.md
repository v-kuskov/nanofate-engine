# One cook when a Task panics

This model states what the wave loop does when a Task panics, and three rules that
a cook holds then. Each rule is one concern, so a failure names the concern.

A wave starts every Task of the wave and waits for all of them before the next wave
starts. That wait is `NoTaskOutlivesTheScope` in `docs/tla/async/scope`. A Task
that panics settles nothing, so the wave never holds every part. The cook writes no
file, and the file that the last cook wrote stays, so the game keeps running on the
Bundle it already reads.

## The states

The model holds one Bundle with two Tasks in one wave, and the file that the last
cook wrote.

| Variable | The code | The model |
| --- | --- | --- |
| `phase` | the cook of one Bundle | idle, cooking, cooked or failed |
| `wave` | the wave being cooked | the Tasks that have not settled |
| `how` | the outcome of one Task | packed or panicked, or none yet |
| `file` | the Bundle file of the form | the file the last cook wrote, or the one this cook wrote |

## The rules

- `APanicWritesNothing`: a cook that meets a panic writes no file.
- `APanicIsNamed`: a cook that meets a panic does not report success.
- `NoPartialFile`: a written Bundle holds a part for every Task of the cook.

## Non-vacuity

A rule that always holds proves little, so each rule was refuted by a copy of
`PanicCook.tla` with one thing broken. Each copy was run once and then deleted. The
copies were throwaway, and this directory does not keep them.

| The copy broke | The rule it refuted, with the shortest path |
| --- | --- |
| `write-on-panic`: `Abort` writes the file anyway, so a failed cook replaces the file the last cook wrote | `APanicWritesNothing` in 4: start a cook, a Task packs, a Task panics, the cook fails. `NoPartialFile` in 4: the same path |
| `silent-panic`: `Panic` leaves the Task unsettled, so the cook fails without naming a panicked Task | `APanicIsNamed` in 4: start a cook, a Task packs, a Task panics, the cook fails |

`NoPartialFile` is the rule that matters to a reader: a Bundle that holds a part for
only some of its Tasks is a file that opens and then dangles a reference. The loop
never writes one, because the file is written once every Task has settled.

## What the model leaves out

- The panic itself. The loop cannot prevent a Task from panicking, because the defect
  is in the Task. The model states what the loop does when it happens.
- The Scope that holds the wave. That every spawned Task is started, that the wave
  settles, and that the Scope re-raises the first panic are `EverySpawnSettles` and
  `NoTaskOutlivesTheScope` in `docs/tla/async/scope`, and this model takes them as
  given.
- The wave loop, which `wave-cook` proves.
- The Debug cook, which keeps a failed Member instead of failing the Bundle, and which
  `debug-cook` proves.

## How to run it

Run from the repo root, on native Windows. `--out` must be a directory that does not
exist yet.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts docs/tla/assets-pipeline/wave-panic/PanicCook.tla --config docs/tla/assets-pipeline/wave-panic/PanicCook.cfg --view docs/tla/assets-pipeline/wave-panic/PanicCook.view.mjs --out <FRESH DIR>

TLC reaches 14 states and 21 steps, and every rule holds.
