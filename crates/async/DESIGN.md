# Async Executor Design

## Goal

System that allows us to run async functions on thread pool.

- No global functions. The user creates an Executor and runs async functions on it.
- Each Executor is independent and owns its own thread pool.
- An Executor is not addressed by name.
- File loading and resource processing use separate Executors.

The code lives in `crates/async`. The package is `async-pool` and the library is `async_pool`, because `async` is a Rust keyword and cannot name a crate in a `use` statement.

## Best practices explored

1. **Do not write the task state machine by hand.** A safe task needs a race-free state machine for polling, waking, cancellation, completion, and panic storage. `async-task` provides that state machine. We use it and own only the scheduler and the workers.
2. **Use a global injector and one local queue per worker.** New Tasks enter the injector. A worker checks its local queue first, then steals a batch from the injector, then steals from another worker. `crossbeam-deque` implements the queues. This is the pattern `async-executor` and `crossbeam-deque` document.
3. **Park idle workers without lost wakeups.** A counting semaphore holds one permit per wake. A worker consumes a permit before it searches again. A new Task adds one permit and wakes one worker. A shutdown fills the permits and wakes all workers.
4. **Isolate blocking work.** A future that blocks holds a worker. A blocking file read or a pipeline compile must run on an Executor that has no other work. Tokio calls this `spawn_blocking`; the async book gives the same rule.
5. **Require `Send + 'static`.** A Task can run on any worker and can outlive the caller, so its future and its output must be `Send + 'static`.
6. **Propagate a Task panic to the awaiter.** A panic in one Task must not kill a worker. `async-task` can store the panic and resume it when the caller awaits the `Task`.
7. **Stop new Spawns before joining workers.** The Executor is not `Clone` and owns its workers, so a Spawn cannot race shutdown. A waker can still reach `schedule` after the stop. `schedule` and `stop` share a gate mutex, so a `schedule` either pushes before the stop or drops the `Runnable` after it.
8. **Drain the queue at shutdown.** A queued Task must be dropped, not left in a queue that no worker will read.
9. **Do not block a worker with `block_on`.** A worker that blocks cannot poll other Tasks. `Executor::block_on` detects a worker thread and panics.
10. **Do not allocate on every poll.** A poll uses the existing Task allocation. `spawn` allocates one Task, which is not a per-frame operation.
11. **Do not join the current worker.** If the last owner is dropped on a worker, `Drop` skips that worker's handle; the worker exits after the current Task returns.

## Alternatives

**Use `async-executor` and wrap it.** This is the shortest path and the scheduler is proven. It makes this crate a thin wrapper and gives less control over shutdown, worker ownership, and the blocking rule. Rejected because the crate would add little value.

**Write a full executor with `RawWaker` and a hand-written task.** This gives full control but adds a large amount of unsafe code and a high risk of lost wakeups or use-after-free. Rejected.

**Use `rayon`.** `rayon` is a data-parallel pool for synchronous jobs. It cannot await a future inside a job. Rejected.

**Use Tokio.** Tokio has a global runtime and a large dependency tree. The goal asks for no global functions and for independent pools that the caller owns. Rejected.

**Use named pools inside one Executor.** This was the first design. It adds a name lookup, a configuration list, and a failure mode for a missing or duplicate name. The caller can get the same isolation by creating one Executor per kind of work. Rejected.

## Decision

- Each `Executor` is one independent thread pool. It owns its worker threads and the queues they read.
- `Executor::new(threads)` creates a new pool. Two Executors share no state.
- `Executor::spawn` takes a future. `Executor::spawn_blocking` takes a blocking closure and runs it on the same Executor. The caller isolates it by using an Executor that has no other work.
- `Executor::block_on` drives a future on the calling thread. It does not use the worker threads.
- `async-task` provides the Task state machine. `crossbeam-deque` provides the queues. `std` provides the locks and the condition variable. There are no other dependencies.

## Interface

```rust
let io = Executor::new(NonZeroUsize::new(2).unwrap());
let compute = Executor::new(NonZeroUsize::new(8).unwrap());

let bytes = io.spawn(async move { read_file(path).await });
let pipeline = compute.spawn(async move { compile_pipeline(source).await });

let result = compute.block_on(async move { (bytes.await, pipeline.await) });
```

A task that must Spawn more work can hold an `Arc<Executor>`. The `Executor` is not `Clone`, because it owns the worker threads.

## Task lifetime

- A `Task` runs until its future returns, or until the caller drops the `Task`.
- Dropping a `Task` cancels it. The executor drops the future on a worker.
- `Task::detach` lets the Task run in the background.
- Awaiting a canceled `Task` panics. `Task::fallible` returns `None` instead.
- A panic in a Task is stored and resumed when the caller awaits the `Task`. A detached Task drops its panic.

## Shutdown

`Executor::drop`:

1. Marks the pool stopped under the gate. No new Spawn can pass the check.
2. Wakes all workers.
3. Joins all workers except the current worker, if `Drop` runs on a worker. A running Task must return before its worker exits. The current worker exits after the current Task returns.
4. Drains the injector. Queued Tasks are dropped and canceled.

`Executor::drop` waits for running Tasks. A Task that never returns makes shutdown wait forever. The caller must ensure that running Tasks can finish.

A Task that is waiting on an external waker is not in a queue. The Executor does not cancel that Task at shutdown. The caller must drop its `Task` handle to cancel it, or let the waker fire. A `Task` handle that is dropped after shutdown cancels the Task because `schedule` drops a `Runnable` that arrives after the stop.

## Commit scope

The commit adds only `crates/async` and the Async glossary entry. `crates/vfs` is separate uncommitted work; it stays out of the workspace and the commit.

## Stress test

### Map

| Module | Interface | Seam | Adapter |
| --- | --- | --- | --- |
| `executor` | `Executor::new`, `Executor::spawn`, `Executor::spawn_blocking`, `Executor::block_on`, `Drop` | The Executor owns one thread pool | The worker threads |
| `pool` | The injector, the worker queues, and the notifier | One pool owns one injector and its worker queues | `async-task` Tasks and `crossbeam-deque` queues |
| `block_on` | `Executor::block_on` | The calling thread drives a future | `std` thread park and wake |

Dependencies: `async-task` and `crossbeam-deque` are in-process. `std` locks and the condition variable are in-process. There are no remote or external services.

### Scenario matrix

| Group | Scenario | Interface | Expectation | Result |
| --- | --- | --- | --- | --- |
| Normal | A caller creates an Executor with four workers. | `Executor::new` | Four workers with the pool. | Clean |
| Normal | A caller spawns `async { 1 + 1 }` and awaits it. | `Executor::spawn`, `Task` | The Task returns `2`. | Clean |
| Normal | Four Tasks wait on a four-way barrier. | `Executor::spawn` | All four Tasks run at the same time. | Clean |
| Normal | A Task spawns and awaits another Task on the same one-worker Executor. | `Executor::spawn`, `Arc<Executor>` | The inner Task runs while the outer Task waits. | Clean |
| Normal | A Task on one Executor spawns and awaits a Task on another Executor. | `Executor::spawn`, `Task` | Both results arrive and neither worker is blocked. | Clean |
| Normal | A caller runs a blocking file read on `io` and a compile on `compute`. | `Executor::spawn_blocking` | `compute` keeps working while `io` is blocked. | Clean |
| Normal | A caller spawns 1,000 Tasks and awaits all of them. | `Executor::spawn` | Every Task returns its own value. | Clean |
| Normal | A caller creates two Executors. | `Executor::new` | Each Executor has its own worker threads. | Clean |
| Edge | The caller drops a `Task` before it completes. | `Task::drop` | The future is dropped and its destructor runs. | Clean |
| Edge | A Task panics while a caller awaits it. | `Task` | The panic reaches the caller and the worker survives. | Clean |
| Edge | A caller uses zero workers. | `Executor::new` | The type is `NonZeroUsize`, so the code does not compile. | Clean |
| Edge | A Task calls `Executor::block_on` on a worker. | `Executor::block_on` | A panic names the worker rule. | Clean |
| Edge | The `Executor` drops with a Task in the injector. | `Executor::drop` | The queued Task is dropped and the worker joins. | Clean |
| Edge | The `Executor` drops while a worker is parked. | `Executor::drop` | The wake fills the permits and the worker exits. | Clean |
| Edge | The last `Arc<Executor>` is dropped inside a Task on that Executor. | `Executor::drop` | `Drop` skips the current worker; the worker exits after the Task returns. | Clean |
| Edge | A waker fires while the `Executor` drops. | `Executor::drop`, `schedule` | The gate serializes the stop and the push; no `Runnable` remains. | Clean |
| Edge | The `Executor` drops while a Task waits on an external waker. | `Executor::drop`, `Task::drop` | The Executor leaves the idle Task; dropping its `Task` cancels it. | Surviving: documented limit |
| Stretch | A caller uses `vfs::load` inside a Task on `io`. | `Executor::spawn` | The future runs as a normal Task; `vfs` must accept the Executor. | Clean, with a documented integration step |
| Stretch | A caller runs two Executors and awaits a Task from each. | `Executor::block_on` | The Tasks do not share queues or workers. | Clean |
| Stretch | A caller spawns a Task for every frame. | `Executor::spawn` | Correct, but `spawn` allocates one Task. The design does not target per-frame Spawn. | Surviving: documented limit |
| Stretch | A caller needs timers or socket readiness. | None | The crate has no reactor. A caller must supply the future that becomes ready. | Surviving: out of scope |

### Ledger

| Finding | Proposed change | Result |
| --- | --- | --- |
| The default `async-task` panic mode lets a Task panic kill a worker. | Use `Builder::propagate_panic(true)` and keep a `catch_unwind` guard. | Landed |
| A waker can read `stopped == false`, then push after `drain`; the `Runnable` stays in the injector and the `Shared` cycle leaks. | Guard the stop check and the injector push with a gate mutex; `stop` sets the flag under the same gate. | Landed |
| Queued Tasks survive in the injector after the workers join. | Drain the injector after the join. | Landed |
| A shutdown wake can be lost because a worker waits on a permit count. | `wake_all` fills the permits before it notifies all workers. | Landed |
| `block_on` on a worker can deadlock the pool. | Mark worker threads and panic in `block_on`. | Landed |
| Zero workers would create a pool that never runs a Task. | `Executor::new` takes `NonZeroUsize`. | Landed |
| Named pools need lookup, duplicate checks, and a missing-name path. | Remove names; each Executor owns its own pool. | Landed |
| `spawn_blocking` can be mistaken for a separate blocking lane. | Document that it holds one worker of the Executor that runs it. | Landed |
| A worker steals from its own queue and can spin. | Skip the worker's own stealer. | Landed |
| A Task can hold the last `Arc<Executor>` and drop it on a worker. `Drop` joined the current worker and panicked. | Skip the current worker in `Drop`; it exits after the current Task returns. | Landed |
| The pool-independence test sampled one worker per Executor. | Block every worker of one Executor and compare the worker ID sets. | Landed |
| The cross-pool await test ran the awaiting future on the caller thread. | Add a test where a spawned Task awaits a Task on another Executor. | Landed |
| Tests called the internal `block_on` free function. | Use `Executor::block_on` through a driver Executor. | Landed |
| `a_task_runs_on_a_worker` asserted the thread-name prefix. | Compare the Task thread ID with the caller thread ID. | Landed |
| The `spawn` docs promised a panic that the public API cannot trigger. | Remove the claim and the internal assert. | Landed |
| `AGENTS.md` did not list the Async context. | Add the Async context to `AGENTS.md`. | Landed |
| A Task that never returns makes `Executor::drop` wait forever. | Document the rule; the caller must let running Tasks finish. | Surviving: documented limit |
| A Task that waits on an external waker is not in a queue, so shutdown cannot find it. | Document that the caller must drop its `Task` handle, or let the waker fire. | Surviving: documented limit |
| The queue is unbounded. | Document that the caller controls the number of Spawns. | Surviving: documented limit |

### Result

The design survives the three walkthrough cycles. The shutdown gate and the current-worker skip close the two shutdown defects. The remaining findings are documented limits: no reactor, no per-frame Spawn budget, an unbounded queue, shutdown waits for running Tasks, and shutdown does not find a Task that waits on an external waker. They are outside the stated goal.
