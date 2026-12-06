# Async

Independent thread-pool executor. Each Executor owns its own Thread Pool and runs Tasks on it.

## Language

**Executor**:
An independent object that runs Tasks. It owns one Thread Pool, and two Executors share no workers.
_Avoid_: runtime, scheduler, global pool, named pool

**Thread Pool**:
The worker threads of one Executor. The Thread Pool polls the Tasks that the Executor spawns.
_Avoid_: pool, threadpool, lane

**Worker**:
One thread of a Thread Pool.
_Avoid_: runner, scheduler thread, executor thread

**Task**:
A spawned future and the handle to its output. Dropping the handle cancels the Task.
_Avoid_: job, future, coroutine

**Spawn**:
The act of handing a future to an Executor. A Spawn returns a Task.
_Avoid_: submit, enqueue, launch

**Scope**:
A span in which the caller runs Tasks over its own borrowed data. A Scope returns after every Task in it finishes or is canceled.
_Avoid_: batch, group, join set, barrier

**Scoped Spawn**:
A Spawn inside a Scope. Its Task borrows the caller's data, so the Scope outlives it. A Scoped Spawn returns no handle.
_Avoid_: borrowed spawn, local spawn

**Blocking Task**:
A Task whose future holds its Worker until it returns. No call marks a Task as blocking; a Blocking Task is an ordinary Task. It belongs on an Executor that has no other work.
_Avoid_: sync task, blocking job, spawn_blocking

**Shutdown**:
The stop of an Executor: no new Spawns, all Workers wake, running Tasks finish, queued Tasks drop, and the Executor joins the Workers.
_Avoid_: close, teardown, abort
