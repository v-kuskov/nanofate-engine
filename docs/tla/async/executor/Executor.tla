---- MODULE Executor ----
\* One Executor over async-executor: the Tasks it accepts, the Workers that run
\* them, and Shutdown.
\*
\* An Executor owns one Thread Pool. A Spawn puts a Task in the queue. A Worker
\* starts it. Dropping the Executor closes the shutdown channel: no new Spawn,
\* every Worker wakes, a running Task finishes, a queued Task drops, and the
\* Executor joins the Workers.
\*
\* The rules, one per concern:
\*
\*   EveryTaskSettlesAtJoin         every Task that the Executor accepted has
\*                                  finished or has been canceled when it joins.
\*   QueuedTasksDropAtShutdown      no Task stays queued when the Executor joins.
\*   NoTaskRunsAfterJoin            no Task runs once the Executor has joined.
\*   WorkerBoundIsRespected         no more Tasks run at one time than the
\*                                  Executor has Workers.
\*
\* A Worker may still start a queued Task while the Executor is stopping, because
\* the shutdown channel wakes Workers that are running async-executor::run and
\* async-executor may poll one more queued Task first. Join waits for that Task
\* to finish, so it settles as finished and no Task runs after Join.
\*
\* The model holds two Tasks and one Worker, so one Task waits in the queue.
\*
\* What this model leaves out:
\*
\*   The panic of a Task and cancellation by dropping the Task handle. The Task
\*   state machine of async-task states those.
\*   The spawn failure of Executor::new: a failed spawn starts no Worker, so the
\*   Executor that answers is the one that every started Worker serves.
\*   The work stealing and the fairness of the Thread Pool. A Worker here takes
\*   any queued Task, and the model does not say when.
\*   Driving a future on a Worker with block_on: the crate panics there, and a
\*   panic is not a state of the Executor.
\*   The outputs and their order.

EXTENDS Naturals, FiniteSets, TLC

Tasks == {"t1", "t2"}
Workers == 1
How == {"none", "queued", "running", "finished", "canceled"}
Phase == {"running", "stopping", "joined"}

VARIABLES phase, how, queue

vars == <<phase, how, queue>>

Running == {t \in Tasks : how[t] = "running"}
Queued == queue

TypeOK ==
  /\ phase \in Phase
  /\ how \in [Tasks -> How]
  /\ queue \in SUBSET Tasks
  /\ \A t \in Tasks : (how[t] = "queued") <=> (t \in queue)

Init ==
  /\ phase = "running"
  /\ how = [t \in Tasks |-> "none"]
  /\ queue = {}

\* The caller hands a future to the Executor.
Spawn(t) ==
  /\ phase = "running"
  /\ how[t] = "none"
  /\ how' = [how EXCEPT ![t] = "queued"]
  /\ queue' = queue \cup {t}
  /\ UNCHANGED phase

\* A Worker starts a queued Task of the Executor.
Start(t) ==
  /\ phase \in {"running", "stopping"}
  /\ how[t] = "queued"
  /\ t \in queue
  /\ Cardinality(Running) < Workers
  /\ how' = [how EXCEPT ![t] = "running"]
  /\ queue' = queue \ {t}
  /\ UNCHANGED phase

\* A Task finishes its poll.
Finish(t) ==
  /\ phase \in {"running", "stopping"}
  /\ how[t] = "running"
  /\ how' = [how EXCEPT ![t] = "finished"]
  /\ UNCHANGED <<phase, queue>>

\* The Executor drops: the shutdown channel closes and every Worker wakes.
Stop ==
  /\ phase = "running"
  /\ phase' = "stopping"
  /\ UNCHANGED <<how, queue>>

\* Shutdown drops a queued Task that no Worker started.
Cancel(t) ==
  /\ phase = "stopping"
  /\ how[t] = "queued"
  /\ how' = [how EXCEPT ![t] = "canceled"]
  /\ queue' = queue \ {t}
  /\ UNCHANGED phase

\* Every Task has settled and every Worker has returned, so the Executor has
\* joined its Workers.
Join ==
  /\ phase = "stopping"
  /\ Running = {}
  /\ Queued = {}
  /\ phase' = "joined"
  /\ UNCHANGED <<how, queue>>

Done ==
  /\ phase = "joined"
  /\ UNCHANGED vars

Next ==
  \/ \E t \in Tasks: Spawn(t) \/ Start(t) \/ Finish(t) \/ Cancel(t)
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

\* No Task runs once the Executor has joined.
NoTaskRunsAfterJoin ==
  phase = "joined" => Running = {}

\* No more Tasks run at one time than the Executor has Workers.
WorkerBoundIsRespected ==
  Cardinality(Running) <= Workers

====





