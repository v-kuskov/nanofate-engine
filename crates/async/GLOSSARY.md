# Async

Independent thread-pool executor. Each Executor owns its own Thread Pool and runs Tasks on it.

## Language

**Executor**:
An independent object that runs Tasks. It owns one Thread Pool, and two Executors share no Workers. Dropping an Executor stops its Thread Pool.
_Avoid_: runtime, scheduler, global pool, named pool

**Thread Pool**:
The Workers of one Executor. The Thread Pool runs the Tasks that the Executor accepts.
_Avoid_: pool, threadpool, lane

**Worker**:
One thread of a Thread Pool. A Worker runs Tasks, and a panic in a Task does not stop it.
_Avoid_: runner, scheduler thread, executor thread

**Task**:
A spawned future, its output, and the handle to it. A Task runs on a Worker of the Executor that accepted it. Dropping the handle cancels the Task.
_Avoid_: job, future, coroutine

**Spawn**:
The act of handing a future to an Executor. A Spawn returns at once with a Task. No Spawn enters after Shutdown starts.
_Avoid_: submit, enqueue, launch

**Shutdown**:
The stop of an Executor: no new Spawns, every Worker wakes, running Tasks finish, queued Tasks drop, and the Executor joins the Workers.
_Avoid_: close, teardown, abort
