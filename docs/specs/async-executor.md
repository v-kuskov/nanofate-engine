# Async executor — spec

This spec defines an Executor — an independently owned Thread Pool that runs Tasks — the Task handle that controls one Task, and the Scope that runs Tasks over the caller's data, and it defines nothing about what a Task computes or when a Task becomes ready.

## Intent

The engine runs file reads, pack mounts and pipeline compiles off the calling thread. It must do so without a global runtime: each kind of work gets its own Executor, so a blocking Task cannot hold the Workers of another kind. The caller needs a fixed answer for six moments — Spawn, await, cancel, panic, Shutdown and Scope — because the VFS and the asset pipeline build on them and cannot defend themselves against a change in the answer.

## Non-goals

- It does not provide a reactor. There are no timers, no socket readiness and no IO completion; a Task must be woken by a waker that the caller supplies.
- It does not bound the number of queued Tasks and does not provide backpressure.
- It does not change the number of Workers after creation.
- It does not provide a global Executor, a global Spawn, or a default Worker count.
- It does not interrupt a Task that does not return.
- It does not mark a closure as blocking work; a Task that blocks is an ordinary Task.
- It does not provide a thread per Blocking Task and does not move a Blocking Task off its Worker.
- It does not return a handle from a Scoped Spawn; a scoped Task cannot be awaited or cancelled on its own.
- It does not promise which thread runs a scoped Task, the thread that opens the Scope included, and it does not promise that this thread runs only its own Tasks.
- It does not promise an order in which Tasks start or run.
- It does not promise a thread name or a Worker index to a caller.
- It does not configure a Worker beyond its count.
- It does not choose which thread drops a future.
- It does not report a panic from a Task that nobody awaits.

## Requirements

- **R1** — An Executor MUST be created with at least one Worker, and a Worker count of zero MUST NOT be representable. *Check:* the constructor takes a nonzero count; a zero count does not compile.
- **R2** — An Executor created with n Workers MUST run n Tasks at the same time. *Check:* `tests::tasks_run_on_several_workers`
- **R3** — Two Executors MUST NOT share a Worker, a queue, or any other state. *Check:* `tests::two_executors_do_not_share_workers`
- **R4** — A Spawn MUST NOT poll the future on the calling thread. *Check:* `tests::a_task_runs_on_a_worker`
- **R5** — Awaiting a Task MUST return the output of its future. *Check:* `tests::spawn_returns_the_task_output`
- **R6** — A Spawn MUST NOT be refused and MUST NOT wait for a free Worker when the queue is long: 1000 Tasks Spawned without an await MUST all complete. *Check:* `tests::a_thousand_tasks_all_complete`
- **R7** — A Task that awaits another Task on the same Executor MUST NOT hold its Worker while it waits, even when the Executor has one Worker. *Check:* `tests::a_task_can_await_another_task_on_the_same_executor`
- **R8** — A Task that awaits a Task on another Executor MUST complete, and neither Executor MUST block the other. *Check:* `tests::a_task_can_await_a_task_on_another_executor`, `tests::tasks_on_different_executors_cross_await`
- **R9** — A Task that blocks MUST hold one Worker of its own Executor until it returns, and MUST NOT stop another Executor. *Check:* `tests::blocking_every_worker_of_one_executor_does_not_stop_another`
- **R10** — Dropping a Task handle MUST drop that Task's future, and MUST NOT interrupt a poll that already started: the future MUST be dropped at its next suspension. *Check:* `tests::dropping_a_task_drops_its_future`, `tests::dropping_a_task_does_not_interrupt_a_poll`
- **R11** — Awaiting a canceled Task MUST panic. The fallible Task handle of a canceled Task MUST return `None` instead. *Check:* `tests::queued_tasks_are_canceled_at_shutdown`, `tests::a_fallible_task_returns_none_when_canceled`
- **R12** — A panic in a Task MUST reach the caller that awaits it, and MUST NOT stop its Worker: after the panic the Executor MUST still run new Tasks. *Check:* `tests::a_task_panic_reaches_the_awaiter_and_the_worker_survives`
- **R13** — Driving a future with an Executor MUST panic when the calling thread is a Worker. *Check:* `tests::block_on_panics_on_a_worker`
- **R14** — Driving a future with an Executor MUST poll it on the calling thread, MUST await Tasks from any Executor, and MUST return the output of that future. *Check:* `tests::block_on_polls_on_the_calling_thread`, `tests::tasks_on_different_executors_cross_await`
- **R15** — Shutdown MUST cancel every Task that is still queued. *Check:* `tests::queued_tasks_are_canceled_at_shutdown`
- **R16** — Shutdown MUST NOT cancel a Task that is suspended and waits for an external waker. *Check:* `tests::dropping_a_task_after_shutdown_cancels_an_idle_task`
- **R17** — A wake that races Shutdown MUST NOT leave a future alive: after Shutdown and after the Task handle is dropped, the future MUST be dropped. *Check:* `tests::shutdown_cancels_a_task_that_is_woken_concurrently`
- **R18** — Shutdown on a Worker thread of the Executor that stops MUST NOT deadlock and MUST NOT join that Worker. *Check:* `tests::an_executor_can_be_dropped_on_its_own_worker`
- **R19** — Shutdown MUST NOT return before every Task that already runs has returned, and MUST join every Worker that it does not run on. *Check:* `tests::shutdown_waits_for_a_running_task`
- **R20** — An Executor handle and a Task handle MUST be `Send` and `Sync`. *Check:* `tests::the_handles_are_send_and_sync`
- **R21** — A Spawn MUST take a future that is `Send + 'static` with an output that is `Send + 'static`. *Check:* the documented signature; a future that is not `Send` does not compile.
- **R22** — The crate MUST NOT expose a global Executor, a global Spawn, or a free function that runs a future. *Check:* the public surface lists the Executor handle, the Task handle, the fallible Task handle and the Scope, and nothing else.
- **R23** — If a Worker cannot start, construction MUST panic and MUST NOT leave the started Workers running. *Check:* code review; no seam can force the failure.
- **R24** — A Scope MUST run every Task Spawned in it and MUST NOT return before every one of them has finished, or has been cancelled and dropped. The thread that opens the Scope MAY run other Tasks of the same Executor while it waits. *Check:* `tests::a_scope_runs_every_task_before_it_returns`
- **R25** — A Scoped Spawn MUST accept a future that borrows the caller's data, MUST require that future and its output to be `Send`, and MUST NOT require the output to be `'static`. It MUST return no handle. The Scope MUST return the outputs of its Tasks in Spawn order when every Scoped Spawn happens directly in the closure. *Check:* `tests::a_scoped_task_borrows_caller_data`, `tests::a_scope_returns_the_outputs_in_spawn_order`
- **R26** — A scoped Task MAY Spawn more scoped Tasks in the same Scope. *Check:* `tests::a_scoped_task_spawns_another_scoped_task`
- **R27** — A Scope MUST finish when every Task in it is Spawned while the Executor has one Worker, including when the Scope is opened inside a Task on that Worker. *Check:* `tests::a_scope_finishes_inside_a_task_on_one_worker`
- **R28** — The first panic that the Scope observes MUST be re-raised at the Scope boundary, and the Tasks that are still in the Scope MUST be cancelled and their futures dropped. A panic of the closure MUST be re-raised as well. *Check:* `tests::a_scoped_task_panic_reaches_the_scope_caller`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a Worker count of zero | pass it to the constructor | does not compile |
| AC2 | R2 | an Executor with 4 Workers | Spawn 4 Tasks that signal a gate and then wait | all 4 signal within 5 s |
| AC3 | R3 | two Executors with 2 Workers each | run 2 Tasks on each and collect their thread ids | the two id sets are disjoint |
| AC4 | R4 | a caller thread | Spawn a Task that records its thread, then await it | the recorded thread differs from the caller's |
| AC5 | R5 | an Executor | Spawn `async { 1 + 1 }` and await it | 2 |
| AC6 | R6 | an Executor with 4 Workers | Spawn 1000 Tasks, then await all of them | the sum of the outputs is 499500 |
| AC7 | R7 | an Executor with 1 Worker | a Task Spawns and awaits another Task on the same Executor | the outer Task returns 42 |
| AC8 | R8 | two Executors | a Task on one awaits a Task on the other | both outputs arrive |
| AC9 | R9 | an Executor whose Workers are all blocked | run a Task on another Executor | that Task returns 42 |
| AC10 | R10 | a Task that holds a guard and then waits | drop the Task handle | the guard's message arrives within 5 s |
| AC11 | R10 | a Task blocked inside its poll | drop the Task handle, then release the poll | the poll finishes before the future is dropped |
| AC12 | R11 | a Task that was queued when its Executor stopped | await it on another Executor | the await panics |
| AC13 | R11 | a Task that was queued when its Executor stopped | await its fallible handle on another Executor | `None` |
| AC14 | R12 | a Task that panics | await it, then run a Task that returns 7 | the panic reaches the caller, then 7 is returned |
| AC15 | R13 | a Task that runs on a Worker | that Task drives a future with the Executor | panics |
| AC16 | R14 | a caller thread | drive a future that returns its own thread | the caller's thread |
| AC17 | R14 | a caller thread | drive a future that awaits a Task from each of two Executors | 42 |
| AC18 | R15 | a 1-Worker Executor with one Task blocked on a channel and one Task queued behind it | drop the Executor while another thread releases the blocked Task | the drop returns, and awaiting the queued Task panics |
| AC19 | R16 | a Task suspended on an external waker | drop the Executor | the future is not dropped; it drops when the Task handle drops |
| AC20 | R17 | a Task suspended on an external waker | wake it on another thread while the Executor drops, 32 rounds | the future is dropped in every round |
| AC21 | R18 | the last owner of an Executor, dropped inside a Task on that Executor | the Task returns | the Task completes and nothing deadlocks |
| AC22 | R19 | a Task blocked on a channel | drop the Executor from another thread while a third thread releases the Task | the drop returns after the Task finished |
| AC23 | R20 | — | require `Send + Sync` of an Executor handle and a Task handle | compiles |
| AC24 | R21 | a future that holds a value that is not `Send` | Spawn it | does not compile |
| AC25 | R22 | the public surface | list every exported item | the Executor handle, the Task handle, the fallible Task handle, the Scope; no free function that runs a future |
| AC26 | R23 | a Worker that cannot start | construct an Executor | panics, and the started Workers do not keep running |
| AC27 | R24 | a Scope with 3 scoped Tasks that block on a gate that another thread releases | the Scope returns | all 3 ran before it returned |
| AC28 | R25 | caller data that is not `'static` | a scoped Task reads and changes it | the Scope returns the changed data |
| AC29 | R25 | 8 scoped Tasks Spawned directly in the closure, where the first Task finishes last | the Scope returns | the outputs are in Spawn order |
| AC30 | R26 | 8 scoped Tasks that each Spawn one Task in the same Scope | the Scope returns | the result holds all 16 outputs |
| AC31 | R27 | an Executor with 1 Worker | a Task on it opens a Scope with 4 scoped Tasks | the Scope returns 4 outputs |
| AC32 | R28 | a Scope whose first Task panics and whose second Task waits on a waker that never fires | call the Scope inside `catch_unwind` | the call is an `Err` that carries the first message, and the second future was dropped |
| AC33 | R28 | a Scope with two panicking Tasks | call the Scope inside `catch_unwind` | the call is an `Err` that carries one of the two messages |

## Open decisions

None. Every gap that this spec found is closed, and the reason is recorded in the requirement or in the non-goal that carries it.

## Verification

- `cargo test -p async-pool` — R2–R20, R24–R28, AC2–AC23, AC27–AC33. Each check name is a test in the `tests` module of the crate.
- `cargo test -p async-pool --doc` — R5, R14, R25 and AC17, AC28, through the crate example and the Scope example. The Scope example uses distinct outputs, so it also decides the order clause of R25.
- `cargo test --all` — the VFS and the asset pipeline still pass after a change to this crate.
- `cargo clippy --workspace --all-targets -- -D warnings` — no warning in the public surface.
- R1, R21 — the documented signature; no compile-fail test exists for AC1 and AC24.
- R22 — the exported item list, read from the crate root. AC25.
- R23 — code review. AC26.
