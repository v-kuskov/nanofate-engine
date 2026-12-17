# One Executor and its Shutdown

This model states what `Executor` guarantees in `crates/async`: every Task it
accepted settles when it joins its Workers, a queued Task drops at Shutdown, no
Task runs after Join, and no more Tasks run at once than the Executor has Workers.

An Executor owns a Thread Pool. A Spawn puts a Task in the queue. A Worker starts
it. Dropping the Executor stops the pool: the shutdown channel closes, no new Spawn
enters, every Worker wakes, a running Task finishes, a queued Task drops, and the
Executor joins the Workers.

The Thread Pool is `async-executor` driven by `workers` OS threads that each run
`block_on(inner.run(shutdown_rx.recv()))`. The model covers the Executor's own
lifecycle: the queue, the Worker bound, Stop, Cancel and Join.

A Worker may still start a queued Task while the Executor is stopping, because the
shutdown channel wakes Workers that are inside `async-executor::run` and
`async-executor` may poll one more queued Task first. Join waits for that Task to
finish, so it settles as finished and no Task runs after Join. The model allows
that start and proves the rules still hold. The model drops
`NoQueuedTaskStartsAfterStop`, because this start after Stop is valid for the
Executor, and it drops `BorrowDropsBeforeGuard` with the Scope that the
Executor no longer owns.

## The states

The model holds two Tasks and one Worker, so one Task waits in the queue.

| Variable | The code | The model |
| --- | --- | --- |
| `phase` | the Executor lifetime | running, stopping or joined |
| `how` | the state of one Task | none, queued, running, finished or canceled |
| `queue` | the Tasks that wait for a Worker | the Tasks that wait for a Worker |

The chart draws these states: "Running, no tasks", "Tasks queued", "Running a
task", "Stopping" and "Joined".

## The rules

- `EveryTaskSettlesAtJoin`: every Task that the Executor accepted has finished or
  has been canceled when it joins.
- `QueuedTasksDropAtShutdown`: no Task stays queued when the Executor joins.
- `NoTaskRunsAfterJoin`: no Task runs once the Executor has joined.
- `WorkerBoundIsRespected`: no more Tasks run at one time than the Executor has
  Workers.

## Non-vacuity

A rule that always holds proves little, so each refutable rule was refuted by a
copy of `Executor.tla` with one thing broken. Each copy was run once and then
deleted.

| The copy broke | The rule it refuted, with the shortest path |
| --- | --- |
| `early-join`: `Join` drops its `Running = {}` and `Queued = {}` guards | `EveryTaskSettlesAtJoin` and `QueuedTasksDropAtShutdown` in 3 steps: spawn a Task, stop the Executor, join the Workers |
| `join-running`: `Join` keeps its `Queued = {}` guard but drops `Running = {}` | `EveryTaskSettlesAtJoin` and `NoTaskRunsAfterJoin` in 4 steps: spawn a Task, start it, stop the Executor, join the Workers |
| `no-worker-bound`: `Start` loses its `Cardinality(Running) < Workers` guard | `WorkerBoundIsRespected` in 4 steps: spawn two Tasks, start both on one Worker |

## What the model leaves out

- The panic of a Task and cancellation by dropping the Task handle. The Task
  state machine of `async-task` states those, and the crate delegates to it.
- The spawn failure of `Executor::new`. A failed spawn starts no Worker, so the
  Executor that answers is the one that every started Worker serves.
- The work stealing and the fairness of the Thread Pool. A Worker here takes any
  queued Task, and the model does not say when.
- Driving a future on a Worker with `block_on`. The crate panics there, and a
  panic is not a state of the Executor.
- The outputs and their order.

## How to run it

Run from the repo root, on native Windows. `--out` must be a directory that does
not exist yet.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts docs/tla/async/executor/Executor.tla --config docs/tla/async/executor/Executor.cfg --view docs/tla/async/executor/Executor.view.mjs --out <FRESH DIR>

TLC reaches 48 states and 79 steps, and every rule holds.
