---- MODULE VfsSandbox ----
EXTENDS Naturals, FiniteSets

\* The sandbox of a Directory Source.
\*
\* A Directory Source serves one physical root. The Virtual Path grammar refuses
\* a parent component, so no path that a caller writes can climb out. A symlink is
\* what the grammar cannot see: a link inside the root may name a file outside it.
\* The Source therefore canonicalizes the resolved path and requires it under the
\* root, and it answers permission-denied when the resolution leaves the root,
\* because an escape is not a miss and must stop the Ordered Read Walk.
\*
\* This model checks the decision, not the string arithmetic. Each request is a
\* Virtual Path whose components resolve to one landing. The answer depends on the
\* operation and on the landing, and the model checks both.
\*
\* The root. The model assumes one physical root that exists and does not change
\* while an operation runs, so `canonical_root` returns the same path on every
\* call. The code canonicalizes the root again on every call, which leaves a
\* window: a caller that swaps the root between the canonicalization and the use
\* reaches a directory that the check did not see. The model does not cover that
\* window and no test covers it. A deferred Source holds no root until its first
\* write, because `write` runs `create_dir_all` on the root before it resolves the
\* path. The trait documents not-found until then, and
\* `a_deferred_source_answers_not_found_before_its_first_write_and_refuses_an_escape_after_it`
\* pins it. That half is intended, so it is not a code defect.
\*
\* A write that replaces a link. A write keeps the last component as written and
\* renames a temporary file over it, so it replaces a symlink instead of writing
\* the file that the link names. A link that names nothing therefore answers ok to
\* a write, and the bytes land on the link's own name, which is inside the root.
\* That is why a write answers ok where a read answers not-found, and why nothing
\* outside the root is touched. The read answers not-found because
\* `fs::canonicalize` follows the link and fails.
\*
\* A missing name behind an escaping link. `linked-dir/new` has no target, so a
\* read cannot resolve it and answers not-found. A write canonicalizes the deepest
\* existing ancestor instead, finds `linked-dir` outside the root, and answers
\* permission-denied. That ancestor rule is the write-side sandbox. The model gives
\* it its own landing, so the rule is checked and not asserted.
\*
\* The Ordered Read Walk. The model holds one Source, so it does not run the walk.
\* `a_refused_path_stops_the_read_walk_and_lets_the_write_walk_continue` in
\* `crates/vfs/tests/sandbox.rs` pins the one rule that these answers carry: a
\* refusal stops a Load, and a refusal does not stop a Save.
\*
\* Two policies are constants, so one model refutes the other:
\*   Checks = "resolved"  the design: the resolved target decides.
\*   Checks = "requested" the naive Source: the requested path is a valid Virtual
\*                        Path, so whatever the link names is served.
\*
\* `Ops` narrows the operations that a run may choose. The refutation sets it to
\* {"write"} on purpose. The old Source delivered a write escape only through an
\* escaping ancestor, because its rename replaced a link instead of the file that
\* the link names. A read escape through a link is a different claim, and the
\* refutation does not make it.
\*
\* A Source either accepts writes or refuses them, and the model covers both. A
\* Source that refuses writes answers permission-denied before it looks at the
\* path.
\*
\* What this model leaves out: the Ordered Read Walk over several Sources, the
\* Listing merge, the Removal, and the not-a-directory answer of a component above
\* the last one. A Removal answers what a Load answers, apart from that component
\* case, because it resolves the path the same way.

CONSTANTS Checks, Ops

ASSUME Checks \in {"resolved", "requested"}
ASSUME Ops \subseteq {"read", "read-dir", "write"} /\ Ops # {}

Requests == {"plain", "inner", "outer", "dangling", "linked-dir/new", "folder"}

\* The landing of every request, once the links are followed. The last two hold no
\* file: one misses inside the root, the other misses behind a link that leaves
\* the root.
Landings == {"inside-file", "inside-dir", "outside-file",
             "nothing-inside", "nothing-behind-escape"}

Lands == [r \in Requests |->
           CASE r = "plain"    -> "nothing-inside"
             [] r = "inner"    -> "inside-file"
             [] r = "outer"    -> "outside-file"
             [] r = "dangling" -> "nothing-inside"
             [] r = "folder"   -> "inside-dir"
             [] OTHER          -> "nothing-behind-escape"]

Answers == {"none", "ok", "not-found", "refused", "not-a-directory", "is-a-directory"}

Refusals == {"none", "writes"}

VARIABLES phase, request, op, refuses, landed, answer, touched

vars == <<phase, request, op, refuses, landed, answer, touched>>

TypeOK ==
  /\ phase \in {"chosen", "resolving", "resolved", "answered"}
  /\ request \in Requests
  /\ op \in Ops \cup {"none"}
  /\ refuses \in Refusals
  /\ landed \in Landings \cup {"none"}
  /\ answer \in Answers
  /\ touched \in {"none", "inside", "outside"}

Init ==
  /\ phase = "chosen"
  /\ \E r \in Requests : request = r
  /\ \E f \in Refusals : refuses = f
  /\ op = "none"
  /\ landed = "none"
  /\ answer = "none"
  /\ touched = "none"

\* The caller asks for one operation. `Ops` decides which operations a run covers.
YouAskForALoad ==
  /\ phase = "chosen"
  /\ "read" \in Ops
  /\ op' = "read"
  /\ phase' = "resolving"
  /\ UNCHANGED <<request, refuses, landed, answer, touched>>

YouAskForAListing ==
  /\ phase = "chosen"
  /\ "read-dir" \in Ops
  /\ op' = "read-dir"
  /\ phase' = "resolving"
  /\ UNCHANGED <<request, refuses, landed, answer, touched>>

YouAskForASave ==
  /\ phase = "chosen"
  /\ "write" \in Ops
  /\ op' = "write"
  /\ phase' = "resolving"
  /\ UNCHANGED <<request, refuses, landed, answer, touched>>

\* Every component is resolved, so the Source now knows the physical target.
TheComponentsResolve ==
  /\ phase = "resolving"
  /\ landed' = Lands[request]
  /\ phase' = "resolved"
  /\ UNCHANGED <<request, op, refuses, answer, touched>>

\* The design: the resolved target decides, and an escape is a refusal.
DesignAnswer(o, l) ==
  CASE o = "write" /\ refuses = "writes" -> "refused"
    [] l = "inside-file"        -> IF o = "read-dir" THEN "not-a-directory" ELSE "ok"
    [] l = "inside-dir"         -> IF o = "read-dir" THEN "ok" ELSE "is-a-directory"
    [] l = "outside-file"       -> "refused"
    [] l = "nothing-inside"     -> IF o = "write" THEN "ok" ELSE "not-found"
    [] OTHER                    -> IF o = "write" THEN "refused" ELSE "not-found"

\* The naive Source: the requested path is a valid Virtual Path, so it serves
\* whatever the link names. It still renames over the target, so a write to an
\* escaping link replaces the link and stays inside the root. Only a write whose
\* deepest existing ancestor leaves the root reaches outside it.
NaiveAnswer(o, l) ==
  CASE o = "write" /\ refuses = "writes" -> "refused"
    [] l = "nothing-inside"     -> IF o = "write" THEN "ok" ELSE "not-found"
    [] l = "nothing-behind-escape" -> IF o = "write" THEN "ok" ELSE "not-found"
    [] l = "inside-file"        -> IF o = "read-dir" THEN "not-a-directory" ELSE "ok"
    [] l = "inside-dir"         -> IF o = "read-dir" THEN "ok" ELSE "is-a-directory"
    [] OTHER                    -> "ok"

Answer(o, l) ==
  IF Checks = "resolved" THEN DesignAnswer(o, l) ELSE NaiveAnswer(o, l)

\* A served operation touches a file. A write to an escaping link replaces the
\* link itself, so only the naive ancestor case touches the outside.
Touch(o, l) ==
  CASE Answer(o, l) # "ok" -> "none"
    [] Checks = "requested" /\ l = "outside-file"
         -> IF o = "write" THEN "inside" ELSE "outside"
    [] Checks = "requested" /\ l = "nothing-behind-escape" -> "outside"
    [] OTHER -> "inside"

TheSourceAnswers ==
  /\ phase = "resolved"
  /\ answer' = Answer(op, landed)
  /\ touched' = Touch(op, landed)
  /\ phase' = "answered"
  /\ UNCHANGED <<request, op, refuses, landed>>

Done ==
  /\ phase = "answered"
  /\ UNCHANGED vars

Next == YouAskForALoad \/ YouAskForAListing \/ YouAskForASave
        \/ TheComponentsResolve \/ TheSourceAnswers \/ Done

Spec == Init /\ [][Next]_vars

\* No byte outside the root is ever read or written.
NothingOutsideIsTouched == touched \in {"none", "inside"}

\* A path that resolves outside the root is refused.
AnEscapeIsRefused ==
  landed = "outside-file" /\ answer # "none" => answer = "refused"

\* A write whose deepest existing ancestor leaves the root is refused.
AWriteBehindAnEscapingAncestorIsRefused ==
  landed = "nothing-behind-escape" /\ op = "write" /\ answer # "none"
    => answer = "refused"

\* A link that names nothing reads as a file that does not exist.
ADanglingLinkIsNotFound ==
  landed = "nothing-inside" /\ op \in {"read", "read-dir"} /\ answer # "none"
    => answer = "not-found"

\* A write to a name that resolves nowhere takes the name itself, which is inside
\* the root, so it answers ok.
AWriteToANothingNameIsServed ==
  landed = "nothing-inside" /\ op = "write" /\ refuses = "none" /\ answer # "none"
    => answer = "ok"

\* A path that resolves inside the root is served.
AFileInsideTheRootReads ==
  landed = "inside-file" /\ op = "read" /\ answer # "none" => answer = "ok"

\* A read of a directory answers is-a-directory, and so does a write to one.
ADirectoryIsNotAFile ==
  landed = "inside-dir" /\ op \in {"read", "write"} /\ refuses = "none"
    /\ answer # "none" => answer = "is-a-directory"

\* A listing of a file answers not-a-directory.
AFileIsNotADirectory ==
  landed = "inside-file" /\ op = "read-dir" /\ answer # "none"
    => answer = "not-a-directory"

\* A Source that refuses writes refuses every write.
AReadOnlySourceRefusesEveryWrite ==
  refuses = "writes" /\ op = "write" /\ answer # "none" => answer = "refused"

\* Every request is answered, so no path is left undecided.
EveryPathIsAnswered == phase = "answered" => answer # "none"

====
