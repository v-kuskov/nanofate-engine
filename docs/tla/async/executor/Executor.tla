---- MODULE Executor ----
\* One Executor: the Tasks it spawns, the Workers that run them, Shutdown and
\* the drop order of a Task's future and its Scope guard.
\*
\* An Executor owns a Thread Pool. A Spawn puts a Task in the queue. A Worker
\* starts it. Dropping the Executor stops the pool: no new Spawn, every Worker
\* wakes, a running Task finishes, a queued Task drops, and the Executor joins
\* the Workers. A scoped Task holds a guard that counts it in the Scope; the
\* future drops before the guard, so a borrow cannot outlive the Scope.
\*
\* The rules, one per concern:
\*
\*   EveryTaskSettlesAtJoin         every Task that the Executor accepted has
\*                                  finished or has been canceled when it joins.
\*   QueuedTasksDropAtShutdown      no Task stays queued when the Executor joins.
\*   NoQueuedTaskStartsAfterStop    a Task that runs after the Executor stops was
\*                                  already running when it stopped.
\*   BorrowDropsBeforeGuard         a Task releases its guard only after its
\*                                  future drops.
\*   WorkerBoundIsRespected         no more Tasks run at one time than the
\*                                  Executor has Workers.
\*
\* The model holds two Tasks and one Worker, so one Task waits in the queue.
\*
\* What this model leaves out:
\*
\*   The panic of a Task, and the closure of a Scope. The Scope model states
\*   those, in docs/tla/async/scope.
\*   The spawn failure of Executor::new: a failed spawn starts no Worker, so the
\*   Executor that answers is the one that every started Worker serves.
\*   The work stealing and the fairness of the Thread Pool. A Worker here takes
\*   any queued Task, and the model does not say when.
\*   The outputs and their order.
EXTENDS Naturals, FiniteSets, TLC

Tasks == {"t1", "t2"}
Workers == 1
How == {"none", "queued", "running", "finished", "canceled"}
Phase == {"running", "stopped", "joined"}

VARIABLES phase, how, queue, future, guard, atStop

vars == <<phase, how, queue, future, guard, atStop>>

Running == {t \in Tasks : how[t] = "running"}
Queued == queue

TypeOK ==
  /\ phase \in Phase
  /\ how \in [Tasks -> How]
  /\ queue \in SUBSET Tasks
  /\ future \in [Tasks -> {"none", "present", "dropped"}]
  /\ guard \in [Tasks -> {"none", "held", "released"}]
  /\ atStop \in SUBSET Tasks

Init ==
  /\ phase = "running"
  /\ how = [t \in Tasks |-> "none"]
  /\ queue = {}
  /\ future = [t \in Tasks |-> "none"]
  /\ guard = [t \in Tasks |-> "none"]
  /\ atStop = {}

\* The caller spawns one scoped Task into the Executor.
Spawn(t) ==
  /\ phase = "running"
  /\ how[t] = "none"
  /\ how' = [how EXCEPT ![t] = "queued"]
  /\ queue' = queue \cup {t}
  /\ future' = [future EXCEPT ![t] = "present"]
  /\ guard' = [guard EXCEPT ![t] = "held"]
  /\ UNCHANGED <<phase, atStop>>

\* A Worker starts a queued Task of the Executor.
Start(t) ==
  /\ phase = "running"
  /\ how[t] = "queued"
  /\ t \in queue
  /\ Cardinality(Running) < Workers
  /\ how' = [how EXCEPT ![t] = "running"]
  /\ queue' = queue \ {t}
  /\ UNCHANGED <<phase, future, guard, atStop>>

\* A Task finishes its poll.
Finish(t) ==
  /\ phase \in {"running", "stopped"}
  /\ how[t] = "running"
  /\ how' = [how EXCEPT ![t] = "finished"]
  /\ UNCHANGED <<phase, queue, future, guard, atStop>>

\* The future of a Task drops. It drops before the guard that counts it.
DropFuture(t) ==
  /\ future[t] = "present"
  /\ how[t] \in {"running", "stopped", "finished"}
  /\ future' = [future EXCEPT ![t] = "dropped"]
  /\ UNCHANGED <<phase, how, queue, guard, atStop>>

\* A Task leaves the Scope. It releases its guard after its future dropped.
ReleaseGuard(t) ==
  /\ guard[t] = "held"
  /\ future[t] = "dropped"
  /\ guard' = [guard EXCEPT ![t] = "released"]
  /\ UNCHANGED <<phase, how, queue, future, atStop>>

\* The Executor drops. No new Spawn, every Worker wakes. The snapshot records
\* which Tasks were running when it stopped.
Stop ==
  /\ phase = "running"
  /\ phase' = "stopped"
  /\ atStop' = Running
  /\ UNCHANGED <<how, queue, future, guard>>

\* Shutdown drains a queued Task that no Worker started. The Task is canceled and
\* its future drops.
Cancel(t) ==
  /\ phase = "stopped"
  /\ how[t] = "queued"
  /\ future[t] = "present"
  /\ how' = [how EXCEPT ![t] = "canceled"]
  /\ queue' = queue \ {t}
  /\ future' = [future EXCEPT ![t] = "dropped"]
  /\ UNCHANGED <<phase, guard, atStop>>

\* Every Task has settled and every future and guard is gone, so the Executor
\* joins its Workers.
Join ==
  /\ phase = "stopped"
  /\ Running = {}
  /\ Queued = {}
  /\ \A t \in Tasks: future[t] \in {"none", "dropped"} /\ guard[t] \in {"none", "released"}
  /\ phase' = "joined"
  /\ UNCHANGED <<how, queue, future, guard, atStop>>

Done ==
  /\ phase = "joined"
  /\ UNCHANGED vars

Next ==
  \/ \E t \in Tasks: Spawn(t) \/ Start(t) \/ Finish(t) \/ DropFuture(t) \/ ReleaseGuard(t) \/ Cancel(t)
  \/ Stop
  \/ Join
  \/ Done

\* --- The rules ------------------------------------------------------------

\* Every Task that the Executor accepted has settled when it joins.
EveryTaskSettlesAtJoin ==
  phase = "joined" =>
    \A t \in Tasks: how[t] \in {"none", "finished", "canceled"}

\* No Task stays queued when the Executor joins.
QueuedTasksDropAtShutdown ==
  phase = "joined" => Queued = {}

\* A Task that runs after the Executor stops was already running at Stop.
NoQueuedTaskStartsAfterStop ==
  phase \in {"stopped", "joined"} => Running \subseteq atStop

\* A Task releases its guard only after its future drops.
BorrowDropsBeforeGuard ==
  \A t \in Tasks: guard[t] = "released" => future[t] = "dropped"

\* No more Tasks run at one time than the Executor has Workers.
WorkerBoundIsRespected ==
  Cardinality(Running) <= Workers

====
