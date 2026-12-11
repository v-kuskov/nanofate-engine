---- MODULE DebugCook ----
\* One Debug cook of one Bundle: four rules that a correct Debug cook holds.
\*
\* A Debug cook writes a Debug Bundle. It packs a Member only when the Bundle
\* Record says that the Member is not current. It writes the Debug Mode Asset
\* of a Member first, then the Name Index, then one transaction that writes the
\* rows, and it then removes what no Root Asset reaches. A cook that dies before
\* the transaction leaves a file that is newer than its row, and a file carries
\* no version of its own, so the next cook cannot see the difference.
\*
\* The four rules, one per concern, so that a failure names the concern:
\*
\*   NoStaleFile               every Member that did not fail holds bytes of
\*                             the source as it is now.
\*   FileAndRowAgree           a Debug Mode Asset exists exactly when its row
\*                             does.
\*   NoOrphan                  no file is left for a Member that the plan
\*                             dropped.
\*   RecordNotTrustedRebuilds  a record that does not trust itself keeps
\*                             nothing.
\*
\* The model states one design, the one this spec asks for: a cook marks the
\* record dirty before it writes the first file, and the transaction clears the
\* mark. Without the mark NoStaleFile breaks, and report.md gives the path.
\*
\* What this model leaves out:
\*
\*   The Release cook. The code guards Keep with the Cook Mode, and the model
\*   states a Debug cook alone.
\*   The two forms of the Output Tree, because no cook action clears a form.
\*   Two Members that were packed from one source, one of which fails. That is
\*   what a row per Member buys, and it needs more state than the chart budget.
\*   The Name Index and the rename rule, which are one branch of the writer.
\*   The processor version, which the model folds into "the record trusts
\*   itself".
\*   The clock, the process and the file system. Crash is any point before the
\*   sweep.
EXTENDS Naturals, TLC

CONSTANTS Members

VARIABLES src, bin, row, planned, how, phase, record, trust, rounds

vars == <<src, bin, row, planned, how, phase, record, trust, rounds>>

None == "none"
Srcs == {"v0", "v1"}
Values == {"none", "v0", "v1"}
Records == {"trusted", "dirty", "untrusted"}
Settled == {"none", "kept", "packed", "failed"}

TypeOK ==
  /\ src \in Srcs
  /\ bin \in [Members -> Values]
  /\ row \in [Members -> Values]
  /\ planned \in SUBSET Members
  /\ how \in [Members -> Settled]
  /\ phase \in {"idle", "cooking", "committed", "done"}
  /\ record \in Records
  /\ trust \in BOOLEAN
  /\ rounds \in 0..2

Init ==
  /\ src = "v0"
  \* The bundle has been cooked once already, and that cook finished.
  /\ bin = [m \in Members |-> "v0"]
  /\ row = [m \in Members |-> "v0"]
  /\ planned = Members
  /\ how = [m \in Members |-> "none"]
  /\ phase = "idle"
  /\ record = "trusted"
  /\ trust = TRUE
  /\ rounds = 0

ChangeSource ==
  /\ phase = "idle"
  /\ src' = IF src = "v0" THEN "v1" ELSE "v0"
  /\ UNCHANGED <<bin, row, planned, how, phase, record, trust, rounds>>

Corrupt ==
  /\ phase = "idle"
  /\ record' = "untrusted"
  /\ UNCHANGED <<src, bin, row, planned, how, phase, trust, rounds>>

Plan ==
  /\ phase = "idle"
  /\ planned' \in {S \in SUBSET Members : S # {}}
  /\ UNCHANGED <<src, bin, row, how, phase, record, trust, rounds>>

Start ==
  /\ phase = "idle"
  /\ rounds < 2
  /\ phase' = "cooking"
  /\ rounds' = rounds + 1
  /\ how' = [m \in Members |-> "none"]
  /\ trust' = (record = "trusted")
  /\ record' = "dirty"
  /\ UNCHANGED <<src, bin, row, planned>>

Keep(m) ==
  /\ phase = "cooking"
  /\ m \in planned
  /\ how[m] = "none"
  /\ trust
  /\ row[m] # None
  /\ bin[m] # None
  /\ row[m] = src
  /\ how' = [how EXCEPT ![m] = "kept"]
  /\ UNCHANGED <<src, bin, row, planned, phase, record, trust, rounds>>

PackOk(m) ==
  /\ phase = "cooking"
  /\ m \in planned
  /\ how[m] = "none"
  /\ bin' = [bin EXCEPT ![m] = src]
  /\ how' = [how EXCEPT ![m] = "packed"]
  /\ UNCHANGED <<src, row, planned, phase, record, trust, rounds>>

PackFail(m) ==
  /\ phase = "cooking"
  /\ m \in planned
  /\ how[m] = "none"
  /\ how' = [how EXCEPT ![m] = "failed"]
  /\ UNCHANGED <<src, bin, row, planned, phase, record, trust, rounds>>

Commit ==
  /\ phase = "cooking"
  /\ \A m \in planned: how[m] # "none"
  /\ row' = [m \in Members |-> IF m \in planned THEN bin[m] ELSE None]
  /\ record' = "trusted"
  /\ phase' = "committed"
  /\ UNCHANGED <<src, bin, planned, how, trust, rounds>>

Sweep ==
  /\ phase = "committed"
  /\ bin' = [m \in Members |-> IF m \in planned THEN bin[m] ELSE None]
  /\ phase' = "done"
  /\ UNCHANGED <<src, row, planned, how, record, trust, rounds>>

Crash ==
  /\ phase \in {"cooking", "committed"}
  /\ phase' = "idle"
  /\ UNCHANGED <<src, bin, row, planned, how, record, trust, rounds>>

Reset ==
  /\ phase = "done"
  /\ phase' = "idle"
  /\ UNCHANGED <<src, bin, row, planned, how, record, trust, rounds>>

Next ==
  \/ ChangeSource
  \/ Corrupt
  \/ Plan
  \/ Start
  \/ \E m \in Members: Keep(m) \/ PackOk(m) \/ PackFail(m)
  \/ Commit
  \/ Sweep
  \/ Crash
  \/ Reset

NoStaleFile ==
  phase = "done" =>
    \A m \in planned: (bin[m] # None /\ how[m] # "failed") => bin[m] = src

FileAndRowAgree ==
  phase = "done" =>
    \A m \in planned: (bin[m] = None) <=> (row[m] = None)

NoOrphan ==
  phase = "done" =>
    \A m \in Members: m \notin planned => bin[m] = None

RecordNotTrustedRebuilds ==
  phase = "done" /\ ~trust =>
    \A m \in planned: how[m] # "kept"

====
