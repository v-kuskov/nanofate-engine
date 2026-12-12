---- MODULE ReadCook ----
\* One Debug cook of one Bundle, keyed by the files that each Member read: the
\* rules a Read Set holds.
\*
\* A Member is packed again when a file that its import read changed. The Read Set
\* is the set of files that the import opened, and the Bundle Record stores the
\* Source Hash of each of them. Two Members that read one file share one hash, and
\* a file that no Member names keys nothing.
\*
\* The three rules, one per concern:
\*
\*   NoStaleMember            a Member that was kept holds the bytes of every file
\*                            it read, as the file is now.
\*   UnreadFileRepacksNothing a cook packs no Member whose files all still match
\*                            its row, so a file that no Member read costs no work.
\*   HashedOnce               a file that two Members read is hashed once per cook.
\*
\* The model holds two Members and three files. Member m1 reads a and b, so it is
\* a source with an include. Member m2 reads a alone, so the two Members share a.
\* File c is read by no Member.
\*
\* The rules read "old", the row as it stood when the cook started, because "row"
\* is what the cook writes as it goes: a rule stated over the live row would hold
\* after every pack and say nothing.
\*
\* What this model leaves out:
\*
\*   The wave loop. WaveCook proves that the loop settles every queued Asset Id;
\*   this proof starts where that one ends, with the Members of one Bundle in
\*   hand.
\*   The bytes. "version" is the version of a file, and "row" is the version that
\*   the record stored. A hash that collides is outside it.
\*   The Bundle Record's trust rule. The model takes the record as trusted, because
\*   debug-cook states that rule.
\*   A Member that fails. The model settles every Member, so no rule needs an
\*   exemption here.
EXTENDS Naturals, FiniteSets, TLC

Members == {"m1", "m2"}
Files == {"a", "b", "c"}
Reads == [m \in Members |-> IF m = "m1" THEN {"a", "b"} ELSE {"a"}]
Versions == 1..2
Settled == {"none", "packed", "kept"}

VARIABLES phase, version, row, old, how, cached, hashes

vars == <<phase, version, row, old, how, cached, hashes>>

TypeOK ==
  /\ phase \in {"idle", "cooking", "cooked"}
  /\ version \in [Files -> Versions]
  /\ row \in [Members -> [Files -> 0..2]]
  /\ old \in [Members -> [Files -> 0..2]]
  /\ how \in [Members -> Settled]
  /\ cached \in SUBSET Files
  /\ hashes \in [Files -> 0..2]

Init ==
  /\ phase = "idle"
  /\ version = [f \in Files |-> 1]
  \* The rows that the cook of an earlier run wrote, so one cook shows every rule.
  /\ row = [m \in Members |-> [f \in Files |-> 1]]
  /\ old = row
  /\ how = [m \in Members |-> "none"]
  /\ cached = {}
  /\ hashes = [f \in Files |-> 0]

Current(m) == \A f \in Reads[m]: row[m][f] = version[f]
WasCurrent(m) == \A f \in Reads[m]: old[m][f] = version[f]

Edit(f) ==
  /\ phase = "idle"
  /\ version' = [version EXCEPT ![f] = 3 - version[f]]
  /\ UNCHANGED <<phase, row, old, how, cached, hashes>>

Start ==
  /\ phase = "idle"
  /\ phase' = "cooking"
  /\ old' = row
  /\ how' = [m \in Members |-> "none"]
  /\ cached' = {}
  /\ hashes' = [f \in Files |-> 0]
  /\ UNCHANGED <<version, row>>

\* The import of a Member opens the files of its Read Set, and each file is hashed
\* once for the whole cook.
HashReads(m) ==
  /\ hashes' = [f \in Files |->
       IF f \in Reads[m] /\ f \notin cached THEN hashes[f] + 1 ELSE hashes[f]]
  /\ cached' = cached \cup Reads[m]

Pack(m) ==
  /\ phase = "cooking"
  /\ how[m] = "none"
  \* The keep decision comes first: a Member that is Current is never packed.
  /\ ~Current(m)
  /\ HashReads(m)
  /\ row' = [row EXCEPT ![m] = [f \in Files |->
       IF f \in Reads[m] THEN version[f] ELSE row[m][f]]]
  /\ how' = [how EXCEPT ![m] = "packed"]
  /\ UNCHANGED <<phase, version, old>>

Keep(m) ==
  /\ phase = "cooking"
  /\ how[m] = "none"
  /\ Current(m)
  /\ HashReads(m)
  /\ how' = [how EXCEPT ![m] = "kept"]
  /\ UNCHANGED <<phase, version, row, old>>

Finish ==
  /\ phase = "cooking"
  /\ \A m \in Members: how[m] # "none"
  /\ phase' = "cooked"
  /\ UNCHANGED <<version, row, old, how, cached, hashes>>

Done ==
  /\ phase = "cooked"
  /\ UNCHANGED vars

Next ==
  \/ \E f \in Files: Edit(f)
  \/ Start
  \/ \E m \in Members: Pack(m) \/ Keep(m)
  \/ Finish
  \/ Done

\* --- The rules ------------------------------------------------------------

\* A kept Member holds the bytes of every file it read, as the file is now.
NoStaleMember ==
  phase = "cooked" =>
    \A m \in Members:
      how[m] = "packed" \/ (how[m] = "kept" /\ WasCurrent(m))

\* A cook packs no Member whose files all still match its row, so a file that no
\* Member read costs no work.
UnreadFileRepacksNothing ==
  phase = "cooked" /\ (\A m \in Members: WasCurrent(m)) =>
    \A m \in Members: how[m] = "kept"

\* A file that two Members read is hashed once per cook.
HashedOnce ==
  \A f \in Files: hashes[f] <= 1

====
