---- MODULE WaveCook ----
\* One Debug cook of one Bundle, cooked in waves: the rules a correct wave cook
\* holds.
\*
\* A cook takes the Root Assets as its first wave. Every Task of a wave packs one
\* Member, and the requests that the Member made become the next wave. The cook
\* ends when a wave settles and asks for nothing. A wave is a map keyed by Asset
\* Id, so an Asset Id enters one wave at most and the loop starts one Task per
\* Asset Id.
\*
\* The seven rules, one per concern, so that a failure names the concern:
\*
\*   OneBakePerId              no Asset Id ever starts two Tasks, for the whole
\*                             cook.
\*   OnePartPerId              no Asset Id ever holds two parts.
\*   EveryQueuedIdSettles      every Asset Id the loop queued is packed or kept
\*                             when the cook ends, so no Task waits for a wave
\*                             that never comes.
\*   NoStaleFile               every Member that did not fail holds the bytes of
\*                             its source as the source is now.
\*   EveryReferenceIsKnown     every Asset Id a part references was queued when
\*                             the part was made, so the loop settles it.
\*   EveryReferenceResolves    every reference names an asset of the same Bundle
\*                             when the cook ends.
\*   NoOrphan                  no file of the Debug Bundle is left for an Asset
\*                             Id that no Root Asset reaches.
\*
\* The first three are the three ways a cook can crash, and the wave loop holds
\* them by construction: the wave is a map keyed by Asset Id, and an Asset Id
\* enters it only when the loop has not seen it. The last four are the rules a
\* loop can still break, and each has a mutant in report.md.
\*
\* The cook starts from the record of an earlier cook, so one cook shows every
\* rule: a Member whose source still matches its row is kept, and a Member whose
\* source changed is packed again.
\*
\* What this model leaves out:
\*
\*   The Release cook. A Member that fails keeps its file here, which is the
\*   Debug rule; a Release cook fails the whole Bundle instead.
\*   The Bundle Record's dirty mark, its trust rule and its commit. The model
\*   takes the record as trusted, because debug-cook states those rules.
\*   The Read Set and the Source Hash. "row" is the one fact the record holds:
\*   the source version that a Member's file was written from.
\*   The layout, the Name Index and the two forms of the Output Tree. "files" is
\*   the Debug Bundle as one set.
\*   The Scope that holds one wave. That a wave settles every Task before the
\*   next wave starts is NoTaskOutlivesTheScope in docs/tla/async/scope.
\*   The second cook. The model starts from a record that an earlier cook wrote,
\*   which is the state a second cook reads.
EXTENDS Naturals, TLC

CONSTANT Ids

\* Asset 1 asks for 2. With three Asset Ids, 2 and 3 ask for each other, so a
\* mutual reference is one of the paths. With two, 2 asks for itself, so the seed
\* of the wave is what stops the loop.
Asks == [i \in Ids |->
  IF i = 1 THEN {2}
  ELSE IF 3 \in Ids THEN (IF i = 2 THEN {3} ELSE {2})
  ELSE {2}]

VARIABLES phase, roots, wave, next, known, bakes, parts, kept, failed, refs,
          files, src, row, waves

vars == <<phase, roots, wave, next, known, bakes, parts, kept, failed, refs,
          files, src, row, waves>>

Phases == {"idle", "cooking", "cooked"}
NoRow == 0
Versions == 1..2

TypeOK ==
  /\ phase \in Phases
  /\ roots \in SUBSET Ids
  /\ wave \in SUBSET Ids
  /\ next \in SUBSET Ids
  /\ known \in SUBSET Ids
  /\ bakes \in [Ids -> 0..2]
  /\ parts \in [Ids -> 0..1]
  /\ kept \in SUBSET Ids
  /\ failed \in SUBSET Ids
  /\ refs \in [Ids -> SUBSET Ids]
  /\ files \in SUBSET Ids
  /\ src \in [Ids -> Versions]
  /\ row \in [Ids -> 0..2]
  /\ waves \in 0..5

Init ==
  /\ phase = "idle"
  /\ roots = {1}
  \* The Debug Bundle that the last cook left: one file per Asset Id.
  /\ files = Ids
  /\ wave = {}
  /\ next = {}
  /\ known = {}
  /\ bakes = [i \in Ids |-> 0]
  /\ parts = [i \in Ids |-> 0]
  /\ kept = {}
  /\ failed = {}
  /\ refs = [i \in Ids |-> {}]
  /\ src = [i \in Ids |-> 1]
  /\ row = [i \in Ids |-> 1]
  /\ waves = 0

\* The author edits one source file, or a Root Asset leaves the config.
Edit(i) ==
  /\ phase = "idle"
  /\ src' = [src EXCEPT ![i] = 3 - src[i]]
  /\ UNCHANGED <<phase, roots, wave, next, known, bakes, parts, kept, failed,
                  refs, files, row, waves>>

Replan ==
  /\ phase = "idle"
  /\ roots' \in {{1}, {2}, {1, 2}}
  /\ UNCHANGED <<phase, wave, next, known, bakes, parts, kept, failed, refs,
                  files, src, row, waves>>

Start ==
  /\ phase = "idle"
  /\ phase' = "cooking"
  /\ waves' = 1
  /\ wave' = roots
  /\ next' = {}
  /\ known' = roots
  /\ bakes' = [i \in Ids |-> 0]
  /\ parts' = [i \in Ids |-> 0]
  /\ kept' = {}
  /\ failed' = {}
  /\ refs' = [i \in Ids |-> {}]
  /\ UNCHANGED <<roots, files, src, row>>

\* One Task of the wave packs its Member. The file lands, the row records the
\* source version, and what the Member asked for joins the next wave.
Pack(i) ==
  /\ phase = "cooking"
  /\ i \in wave
  /\ bakes' = [bakes EXCEPT ![i] = bakes[i] + 1]
  /\ parts' = [parts EXCEPT ![i] = 1]
  /\ row' = [row EXCEPT ![i] = src[i]]
  /\ refs' = [refs EXCEPT ![i] = Asks[i]]
  /\ known' = known \cup Asks[i]
  /\ next' = next \cup (Asks[i] \ known)
  /\ wave' = wave \ {i}
  /\ files' = files \cup {i}
  /\ UNCHANGED <<phase, roots, kept, failed, src, waves>>

\* One Task of the wave keeps its Member, because the record holds its file as
\* current: the source version matches the row, so no bytes are written.
Keep(i) ==
  /\ phase = "cooking"
  /\ i \in wave
  /\ row[i] # NoRow
  /\ row[i] = src[i]
  /\ bakes' = [bakes EXCEPT ![i] = bakes[i] + 1]
  /\ kept' = kept \cup {i}
  /\ refs' = [refs EXCEPT ![i] = Asks[i]]
  /\ known' = known \cup Asks[i]
  /\ next' = next \cup (Asks[i] \ known)
  /\ wave' = wave \ {i}
  /\ UNCHANGED <<phase, roots, parts, failed, files, src, row, waves>>

\* One Task of the wave fails. A Debug cook keeps the file that the last cook
\* wrote, so the Member joins "kept" and no bytes are written.
Fail(i) ==
  /\ phase = "cooking"
  /\ i \in wave
  /\ bakes' = [bakes EXCEPT ![i] = bakes[i] + 1]
  /\ failed' = failed \cup {i}
  /\ kept' = kept \cup {i}
  /\ refs' = [refs EXCEPT ![i] = Asks[i]]
  /\ known' = known \cup Asks[i]
  /\ next' = next \cup (Asks[i] \ known)
  /\ wave' = wave \ {i}
  /\ UNCHANGED <<phase, roots, parts, files, src, row, waves>>

\* The wave settles and asked for more, so the next wave starts.
NextWave ==
  /\ phase = "cooking"
  /\ wave = {}
  /\ next # {}
  /\ wave' = next
  /\ next' = {}
  /\ waves' = waves + 1
  /\ UNCHANGED <<phase, roots, known, bakes, parts, kept, failed, refs, files,
                  src, row>>

\* The last wave settles and asked for nothing. The cook removes every file that
\* no Member of this cook holds.
Sweep ==
  /\ phase = "cooking"
  /\ wave = {}
  /\ next = {}
  /\ files' = {i \in Ids : parts[i] = 1} \cup kept
  /\ phase' = "cooked"
  /\ UNCHANGED <<roots, wave, next, known, bakes, parts, kept, failed, refs,
                  src, row, waves>>

Done ==
  /\ phase = "cooked"
  /\ UNCHANGED vars

Next ==
  \/ \E i \in Ids: Edit(i)
  \/ Replan
  \/ Start
  \/ \E i \in Ids: Pack(i) \/ Keep(i) \/ Fail(i)
  \/ NextWave
  \/ Sweep
  \/ Done

\* --- The rules ------------------------------------------------------------

\* No crash: the loop starts one Task per Asset Id, for the whole cook.
OneBakePerId == \A i \in Ids: bakes[i] <= 1

\* No crash: no Asset Id ever holds two parts.
OnePartPerId == \A i \in Ids: parts[i] <= 1

\* No crash: no Task waits for a wave that never comes.
EveryQueuedIdSettles ==
  phase = "cooked" =>
    known \subseteq {i \in Ids : parts[i] = 1} \cup kept

\* A Debug cook: every Member that did not fail holds the bytes of its source as
\* the source is now.
NoStaleFile ==
  phase = "cooked" =>
    \A i \in {j \in Ids : parts[j] = 1} \cup kept:
      i \in failed \/ row[i] = src[i]

\* A reference is never dangling, at any point of the cook.
EveryReferenceIsKnown ==
  \A i \in Ids: refs[i] \subseteq known

\* Every reference names an asset of the same Bundle when the cook ends.
EveryReferenceResolves ==
  phase = "cooked" =>
    \A i \in {j \in Ids : parts[j] = 1}:
      refs[i] \subseteq {j \in Ids : parts[j] = 1} \cup kept

\* On success the Bundle holds no file that no Root Asset reaches.
NoOrphan ==
  phase = "cooked" =>
    files \subseteq known

====
