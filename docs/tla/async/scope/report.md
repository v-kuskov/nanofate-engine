# One Scope of one Executor

This model states what `Executor::scope` guarantees in `crates/async`, and three
rules that a Scope holds. Each rule is one concern, so a failure names the concern.

A Scope runs Tasks that borrow the caller's data. The caller spawns them from one
closure; the closure returns; the Scope waits until every Task in it has finished or
has been canceled, then gives the outputs back in spawn order. The first panic
observed in a Task is re-raised once the rest are canceled and dropped.

The cook's wave is this Scope and nothing else. The cook opens a Scope, spawns one
Task per Member of the wave into it, and the Scope returns only once the wave has
settled. No cook-specific wait exists, so this rule belongs to the Async context. The
wave models under `docs/tla/assets-pipeline/` take it by name.

## The states

The model holds three Tasks and two Workers, so one Task waits in the queue and a
panic can cancel it.

| Variable | The code | The model |
| --- | --- | --- |
| `phase` | one `Executor::scope` call | spawning, draining or returned |
| `spawned` | the Tasks that `Scope::spawn` accepted | the Tasks that the Scope holds |
| `how` | the state of one Task in the Scope | none, queued, running, finished, canceled or panicked |
| `panics` | the first panic payload the Scope keeps | whether a Task has panicked |

The chart draws these states: "Spawning", "Draining", "Draining [a task panicked]"
and "Returned".

## The rules

- `NoTaskOutlivesTheScope`: no Task of the Scope is queued or running when the Scope
  returns.
- `EverySpawnSettles`: every Task that the Scope accepted has finished, has been
  canceled or has panicked when the Scope returns.
- `AWorkerBoundIsRespected`: no more Tasks of the Scope run at one time than the
  Executor has Workers.

`NoTaskOutlivesTheScope` and `EverySpawnSettles` are two rules and not one. A Scope
can return with nothing queued and nothing running and still have dropped a Task,
and that is the failure the `drop-task` copy reaches: the Task leaves the Scope
without settling, so nothing waits for it and nothing reports it.

## Non-vacuity

A rule that always holds proves little, so each rule was refuted by a copy of
`Scope.tla` with one thing broken. Each copy was run once and then deleted. The
copies were throwaway, and this directory does not keep them.

| The copy broke | The rule it refuted, with the shortest path |
| --- | --- |
| `early-return`: `Return` loses its `Unsettled = {}` guard, so the Scope returns while Tasks are still queued or running | `NoTaskOutlivesTheScope` in 3 steps, `EverySpawnSettles` in 3: spawn a Task, close the closure, return |
| `drop-task`: `Return` sets every queued and running Task to "none" instead of waiting for it, so the Task leaves the Scope without settling | `EverySpawnSettles` in 3: the same path. `NoTaskOutlivesTheScope` still holds, because nothing is left queued or running |
| `no-worker-bound`: `Start` loses its `Cardinality(Running) < Workers` guard | `AWorkerBoundIsRespected` in 7: spawn three Tasks, close the closure, start three Tasks on two Workers |

`no-worker-bound` needs seven steps because every Task must be spawned and the
closure must return before the bound can be passed.

## What the model leaves out

- The outputs. The code returns them in spawn order when every Spawn happens in the
  closure, which is the case the wave uses. A Spawn from inside a Task leaves the
  order unspecified, and no rule here reads it.
- The work stealing and the fairness of the Thread Pool. A Worker takes any queued
  Task, and the model does not say when.
- The borrow that a Scoped Spawn makes. That a Scoped Task cannot outlive the Scope
  is the lifetime rule of the Rust type and not a state of this model.
- The panic payload, and a panic in the closure itself. The model records that a Task
  panicked, and no more.

## How to run it

Run from the repo root, on native Windows. `--out` must be a directory that does not
exist yet.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts docs/tla/async/scope/Scope.tla --config docs/tla/async/scope/Scope.cfg --view docs/tla/async/scope/Scope.view.mjs --out <FRESH DIR>

TLC reaches 207 states and 377 steps, and every rule holds.
