# One Executor and its Shutdown

This model states what an Executor guarantees in `crates/async`: every Task it
accepted settles when it joins its Workers, a queued Task drops at Shutdown, no
queued Task starts after Stop, the future of a Task drops before its Scope guard,
and no more Tasks run at once than the Executor has Workers.

An Executor owns a Thread Pool. A Spawn puts a Task in the queue. A Worker starts
it. Dropping the Executor stops the pool: no new Spawn, every Worker wakes, a
running Task finishes, a queued Task drops, and the Executor joins the Workers. A
scoped Task holds a guard that counts it in the Scope; the future drops before the
guard, so a borrow cannot outlive the Scope.

## The states

The model holds two Tasks and one Worker, so one Task waits in the queue.

| Variable | The code | The model |
| --- | --- | --- |
| `phase` | the Executor lifetime | running, stopped or joined |
| `how` | the state of one Task | none, queued, running, finished or canceled |
| `queue` | the injection queue and local deques | the Tasks that wait for a Worker |
| `future` | the future inside the Task | present or dropped |
| `guard` | the `ScopeGuard` that counts the Task in the Scope | held or released |
| `atStop` | the Tasks that were running when the Executor dropped | the snapshot of the running Tasks |

The chart draws these states: "Running, no tasks", "Tasks queued", "Running a
task", "Stopped" and "Joined".

## The rules

- `EveryTaskSettlesAtJoin`: every Task that the Executor accepted has finished or
  has been canceled when it joins.
- `QueuedTasksDropAtShutdown`: no Task stays queued when the Executor joins.
- `NoQueuedTaskStartsAfterStop`: a Task that runs after the Executor stops was
  already running when it stopped.
- `BorrowDropsBeforeGuard`: a Task releases its guard only after its future drops.
- `WorkerBoundIsRespected`: no more Tasks run at one time than the Executor has
  Workers.

## Non-vacuity

A rule that always holds proves little, so each rule was refuted by a copy of
`Executor.tla` with one thing broken. Each copy was run once and then deleted.

| The copy broke | The rule it refuted, with the shortest path |
| --- | --- |
| `drop-settle-check`: `Join` drops its running, queued and dropped-future guards | `EveryTaskSettlesAtJoin` in 3 steps: spawn a Task, stop the Executor, join the Workers |
| `skip-queued-drain`: `Join` keeps only its running guard, so a queued Task is left in the queue | `EveryTaskSettlesAtJoin` and `QueuedTasksDropAtShutdown` in the same path: spawn a Task, stop the Executor, join the Workers |
| `start-after-stop`: `Start` accepts the stopped phase | `NoQueuedTaskStartsAfterStop` in 3 steps: spawn a Task, stop the Executor, a Worker starts the Task |
| `guard-before-future`: `ReleaseGuard` drops its dropped-future guard | `BorrowDropsBeforeGuard` in 2 steps: spawn a Task, release its guard before the future drops |
| `no-worker-bound`: `Start` drops its Worker bound | `WorkerBoundIsRespected` in 4 steps: spawn two Tasks, start both on one Worker |

## What the model leaves out

- The panic of a Task and the closure of a Scope. `docs/tla/async/scope` states
  those rules.
- The spawn failure of `Executor::new`. A failed spawn starts no Worker and no Task
  is accepted, so the Executor that answers is the one that every started Worker
  serves.
- The work stealing and the fairness of the Thread Pool. A Worker takes any queued
  Task, and the model does not say when.
- The outputs and their order.

## How to run it

Run from the repo root, on native Windows. `--out` must be a directory that does
not exist yet.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts docs/tla/async/executor/Executor.tla --config docs/tla/async/executor/Executor.cfg --view docs/tla/async/executor/Executor.view.mjs --out <FRESH DIR>

TLC reaches 203 states and 395 steps, and every rule holds.
