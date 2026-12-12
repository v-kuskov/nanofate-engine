---- MODULE PanicCook ----
\* One cook of one Bundle when a Task panics: the rules the wave loop holds.
\*
\* A wave starts every Task of the wave and waits for all of them before the next
\* wave starts. A Task that panics settles nothing, so the wave never holds every
\* part, and the cook writes no file. The file that the last cook wrote stays, so
\* the game keeps running on the Bundle it already reads.
\*
\* The three rules, one per concern:
\*
\*   APanicWritesNothing  a cook that meets a panic writes no file.
\*   APanicIsNamed        a cook that meets a panic does not report success.
\*   NoPartialFile        a written Bundle holds a part for every Task of the cook.
\*
\* What this model leaves out:
\*
\*   The panic itself. The loop cannot prevent a Task from panicking, because the
\*   defect is in the Task. The model states what the loop does when it happens.
\*   The Scope that holds the wave. That every spawned Task is started, that the
\*   wave settles, and that the Scope re-raises the first panic are
\*   EverySpawnSettles and NoTaskOutlivesTheScope in docs/tla/async/scope.
\*   The wave loop, which WaveCook proves.
\*   The Debug cook, which keeps a failed Member instead of failing the Bundle, and
\*   which debug-cook proves.
EXTENDS Naturals, FiniteSets, TLC

Tasks == {"t1", "t2"}
How == {"none", "packed", "panicked"}

VARIABLES phase, wave, how, file

vars == <<phase, wave, how, file>>

TypeOK ==
  /\ phase \in {"idle", "cooking", "cooked", "failed"}
  /\ wave \in SUBSET Tasks
  /\ how \in [Tasks -> How]
  /\ file \in {"old", "new"}

Init ==
  /\ phase = "idle"
  /\ wave = {}
  /\ how = [t \in Tasks |-> "none"]
  \* The file that the last cook wrote, so a cook that fails has one to keep.
  /\ file = "old"

Start ==
  /\ phase = "idle"
  /\ phase' = "cooking"
  /\ wave' = Tasks
  /\ how' = [t \in Tasks |-> "none"]
  /\ UNCHANGED <<file>>

Pack(t) ==
  /\ phase = "cooking"
  /\ t \in wave
  /\ wave' = wave \ {t}
  /\ how' = [how EXCEPT ![t] = "packed"]
  /\ UNCHANGED <<phase, file>>

Panic(t) ==
  /\ phase = "cooking"
  /\ t \in wave
  /\ wave' = wave \ {t}
  /\ how' = [how EXCEPT ![t] = "panicked"]
  /\ UNCHANGED <<phase, file>>

\* Every Task of the wave settled. A cook whose Tasks all packed writes its file.
Write ==
  /\ phase = "cooking"
  /\ wave = {}
  /\ \A t \in Tasks: how[t] = "packed"
  /\ phase' = "cooked"
  /\ file' = "new"
  /\ UNCHANGED <<wave, how>>

\* Every Task of the wave settled, and one of them did not pack. The cook fails
\* and the file that the last cook wrote stays.
Abort ==
  /\ phase = "cooking"
  /\ wave = {}
  /\ ~(\A t \in Tasks: how[t] = "packed")
  /\ phase' = "failed"
  /\ UNCHANGED <<wave, how, file>>

Done ==
  /\ phase \in {"cooked", "failed"}
  /\ UNCHANGED vars

Next ==
  \/ Start
  \/ \E t \in Tasks: Pack(t) \/ Panic(t)
  \/ Write
  \/ Abort
  \/ Done

\* --- The rules ------------------------------------------------------------

\* A cook that meets a panic writes no file.
APanicWritesNothing ==
  phase = "failed" => file = "old"

\* A cook that meets a panic does not report success.
APanicIsNamed ==
  phase = "failed" => \E t \in Tasks: how[t] = "panicked"

\* A written Bundle holds a part for every Task of the cook.
NoPartialFile ==
  file = "new" => \A t \in Tasks: how[t] = "packed"

====
