---- MODULE Scope ----
\* One Scope of one Executor: the rule that a Scope returns only after every Task
\* spawned into it has settled.
\*
\* A Scope runs Tasks that borrow the caller's data. The caller spawns them from
\* one closure, the closure returns, and Executor::scope waits until every Task in
\* the Scope has finished or has been canceled, then gives back their outputs in
\* spawn order. The first panic observed in a Task is re-raised once the rest are
\* canceled and dropped.
\*
\* The three rules, one per concern:
\*
\*   NoTaskOutlivesTheScope          no Task of the Scope is queued or running when the
\*                            Scope returns.
\*   EverySpawnSettles        every Task that the Scope accepted has finished, has
\*                            been canceled or has panicked when the Scope returns.
\*   AWorkerBoundIsRespected  no more Tasks of the Scope run at one time than the
\*                            Executor has Workers.
\*
\* The model holds three Tasks and two Workers, so one Task waits in the queue and
\* a panic can cancel it.
\*
\* What this model leaves out:
\*
\*   The outputs. The code returns them in spawn order when every Spawn happens in
\*   the closure, which is the case this model states; a Spawn from inside a Task
\*   leaves the order unspecified, and no rule here reads it.
\*   The work stealing and the fairness of the Thread Pool. A Worker here takes any
\*   queued Task, and the model does not say when.
\*   The borrow that a Scoped Spawn makes. That a Scoped Task cannot outlive the
\*   Scope is the lifetime rule of the Rust type and not a state of this model.
\*   The panic payload, and a panic in the closure itself. The model records that a
\*   Task panicked, and no more.
EXTENDS Naturals, FiniteSets, TLC

Tasks == {"t1", "t2", "t3"}
Workers == 2
How == {"none", "queued", "running", "finished", "canceled", "panicked"}
Settled == {"finished", "canceled", "panicked"}

VARIABLES phase, spawned, how, panics

vars == <<phase, spawned, how, panics>>

Running == {t \in Tasks : how[t] = "running"}
Unsettled == {t \in Tasks : how[t] \in {"queued", "running"}}

TypeOK ==
  /\ phase \in {"spawning", "draining", "returned"}
  /\ spawned \in SUBSET Tasks
  /\ how \in [Tasks -> How]
  /\ panics \in 0..1

Init ==
  /\ phase = "spawning"
  /\ spawned = {}
  /\ how = [t \in Tasks |-> "none"]
  /\ panics = 0

\* The caller spawns one Task into the Scope. The closure has not returned yet.
Spawn(t) ==
  /\ phase = "spawning"
  /\ t \notin spawned
  /\ spawned' = spawned \cup {t}
  /\ how' = [how EXCEPT ![t] = "queued"]
  /\ UNCHANGED <<phase, panics>>

\* The closure returns. The Scope now drains, and no Spawn can join it.
Close ==
  /\ phase = "spawning"
  /\ phase' = "draining"
  /\ UNCHANGED <<spawned, how, panics>>

\* A Worker takes a queued Task of the Scope.
Start(t) ==
  /\ phase = "draining"
  /\ how[t] = "queued"
  /\ Cardinality(Running) < Workers
  /\ how' = [how EXCEPT ![t] = "running"]
  /\ UNCHANGED <<phase, spawned, panics>>

\* A Task returns.
Finish(t) ==
  /\ phase = "draining"
  /\ how[t] = "running"
  /\ how' = [how EXCEPT ![t] = "finished"]
  /\ UNCHANGED <<phase, spawned, panics>>

\* A Task panics. The Scope records the first panic and cancels the rest.
Panic(t) ==
  /\ phase = "draining"
  /\ how[t] = "running"
  /\ how' = [how EXCEPT ![t] = "panicked"]
  /\ panics' = 1
  /\ UNCHANGED <<phase, spawned>>

\* After a panic the Scope cancels the Tasks that have not started.
Cancel(t) ==
  /\ phase = "draining"
  /\ panics = 1
  /\ how[t] = "queued"
  /\ how' = [how EXCEPT ![t] = "canceled"]
  /\ UNCHANGED <<phase, spawned, panics>>

\* Every Task of the Scope has settled, so the Scope returns.
Return ==
  /\ phase = "draining"
  /\ Unsettled = {}
  /\ phase' = "returned"
  /\ UNCHANGED <<spawned, how, panics>>

Done ==
  /\ phase = "returned"
  /\ UNCHANGED vars

Next ==
  \/ \E t \in Tasks: Spawn(t)
  \/ Close
  \/ \E t \in Tasks: Start(t) \/ Finish(t) \/ Panic(t) \/ Cancel(t)
  \/ Return
  \/ Done

\* --- The rules ------------------------------------------------------------

\* No Task of the Scope is queued or running when the Scope returns.
NoTaskOutlivesTheScope ==
  phase = "returned" => Unsettled = {}

\* Every Task that the Scope accepted has settled when the Scope returns.
EverySpawnSettles ==
  phase = "returned" =>
    \A t \in spawned: how[t] \in Settled

\* No more Tasks of the Scope run at one time than the Executor has Workers.
AWorkerBoundIsRespected ==
  Cardinality(Running) <= Workers

====
