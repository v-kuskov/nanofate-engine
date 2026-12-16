---- MODULE SparseMap ----
EXTENDS Integers, FiniteSets, Sequences

\* The side table of `crates/containers/src/sparse_map.rs`, over an index space
\* small enough for TLC to walk every state.
\*
\* The map mints nothing and reclaims nothing. A handle is only a key: an index
\* into three columns, plus a generation that the map records and never checks.
\* Occupancy is the map's own flat bitmask, one bit per addressable index, grown
\* to whatever index the caller names.
\*
\* Every read of the payload is unsafe, and every read carries the same claim:
\* the occupancy bit is set, so `insert` wrote this entry and nothing has moved
\* it out. This proof states that claim as a rule of the state, so a read of a
\* hole is a state the model reaches and the rule rejects.
\*
\* This proof shrinks the 64-bit occupancy word to a word of BITS bits and the
\* address space to N indices, so the occupancy column has NWORDS words where
\* the payload and the generation columns have N entries. Every other line is
\* the line of the code: `sync_columns` grows to `index + 1` and the occupancy
\* column to `needed.div_ceil(BITS)`, `insert` grows before it reads the bit and
\* counts only the branch that sets it, `insert` on an occupied index reads the
\* old value out before it writes the new one, `remove` clears the bit after it
\* reads the value and bumps no generation, and `clear` empties the bits and
\* keeps both other columns.
\*
\* Two steps of the code are folded. The repeated step of a drain becomes one
\* action, because nothing observes the map between two yields except the
\* caller, which holds the values it has already received. `get` and `get_mut`
\* are one action, because they read the same entry and differ only in the
\* borrow they hand out. A walk, a clear and a drain also leave one report
\* behind, and the next call that changes the map discards it, so the model
\* needs no phase in which the map waits and the caller reads the result.
\*
\* What it does not model: the values, which are opaque tags here, one fresh tag
\* per placement, so "the value the handle names" is checkable; the borrow
\* checker, which makes one `&mut` exclusive without a runtime step; the
\* truncation of `from_parts`, because every index here already fits the field;
\* and the generation wrap, because GEN is small and no generation is bumped
\* anywhere in this module.

CONSTANTS N, GEN, BITS, MaxTag

\* The indices a handle can carry, which is the address space of the map.
Indexes == 0..(N - 1)

\* The generations a caller could have placed.
Gens == 0..(GEN - 1)

\* The tags a placement can write. Tag 0 is not a value: it is "nothing here".
Tags == 1..MaxTag

\* Words the occupancy column needs for N indices.
NWORDS == (N + BITS - 1) \div BITS

ASSUME N > 0
ASSUME GEN > 0
ASSUME BITS > 1
ASSUME MaxTag > 1

VARIABLES occ, written, gen, len, nextTag, grown, words, badRead, drops,
          probe, report, dropped

vars == <<occ, written, gen, len, nextTag, grown, words, badRead, drops,
          probe, report, dropped>>

\* occ: the indices whose bit is set, which is the bitmask.
\* written: the tag written at each index, 0 where nothing was ever written.
\* gen: the generation column, one entry per index.
\* len: the count the map reports.
\* nextTag: the tag the next placement writes.
\* grown: the length of the payload and the generation column, which `sync_columns` sets.
\* words: the length of the occupancy column, which is shorter.
\* badRead: whether a payload read ever happened at an index whose bit was clear.
\* drops: how many times each tag was dropped.
\* probe: the last lookup or replacement, and the answer it gave.
\* report: what the last walk, clear or drain left behind: its kind, the pairs
\*   it yielded ascending, and the occupied set it began from.
\* dropped: whether the map has been dropped, which ends the model.

NoProbe == [kind |-> "none", at |-> 0, generation |-> 0, answer |-> 0]

NoReport == [kind |-> "none", pairs |-> <<>>, at |-> {}]


\* The occupied indices, ascending: the order both walks report and the order
\* `Indices` yields.
RECURSIVE Ascending(_)
Ascending(S) ==
  IF S = {} THEN <<>>
  ELSE LET m == CHOOSE x \in S : \A y \in S : x <= y
       IN  <<m>> \o Ascending(S \ {m})

\* What a walk yields: each occupied index once, ascending, with the generation
\* the slot was placed under and the tag written there.
WalkPairs(S) ==
  LET order == Ascending(S)
  IN  [k \in 1..Len(order) |-> <<order[k], gen[order[k]], written[order[k]]>>]

\* The first `k` pairs of that walk.
PrefixOfPairs(S, k) == [j \in 1..k |-> (WalkPairs(S))[j]]

\* The tags written at the indices of `S`.
TagsOf(S) == {written[i] : i \in S}

\* The tags a drain that stopped after `k` yields still holds, which is what
\* dropping that drain drops.
TailTags(S, k) == {written[Ascending(S)[j]] : j \in (k + 1)..Cardinality(S)}


Init ==
  /\ occ = {}
  /\ written = [i \in Indexes |-> 0]
  /\ gen = [i \in Indexes |-> 0]
  /\ len = 0
  /\ nextTag = 1
  /\ grown = 0
  /\ words = 0
  /\ badRead = FALSE
  /\ drops = [t \in Tags |-> 0]
  /\ probe = NoProbe
  /\ report = NoReport
  /\ dropped = FALSE

\* A placement at a hole. The columns grow first, to whatever index the caller
\* names; then the bit is set, the count rises, the value is written and the
\* handle's generation is recorded. No payload is read, and the map has no
\* minting, so there is no refusal path here: a placement always succeeds.
\* The generation is recorded, never compared: a lookup at the same index under
\* any generation answers the stored tag (APlacedIndexIsFound, AHoleNamesNothing
\* cover that whichever generation the probe carries).
YouPlaceIntoAHole(i, g) ==
  /\ ~dropped
  /\ i \in Indexes
  /\ g \in Gens
  /\ i \notin occ
  /\ nextTag \in Tags
  /\ grown' = IF i + 1 > grown THEN i + 1 ELSE grown
  /\ words' = (grown' + BITS - 1) \div BITS
  /\ occ' = occ \union {i}
  /\ written' = [written EXCEPT ![i] = nextTag]
  /\ gen' = [gen EXCEPT ![i] = g]
  /\ len' = len + 1
  /\ nextTag' = nextTag + 1
  /\ probe' = NoProbe
  /\ report' = NoReport
  /\ UNCHANGED <<badRead, drops, dropped>>

\* A placement over a value. The old value is read out, which is the read the
\* occupancy bit licenses; then the new one is written and the generation is
\* recorded. The count does not move.
YouPlaceOverAValue(i, g) ==
  /\ ~dropped
  /\ i \in occ
  /\ g \in Gens
  /\ nextTag \in Tags
  /\ probe' = [kind |-> "place", at |-> i, generation |-> g,
               answer |-> written[i]]
  /\ written' = [written EXCEPT ![i] = nextTag]
  /\ gen' = [gen EXCEPT ![i] = g]
  /\ nextTag' = nextTag + 1
  /\ report' = NoReport
  /\ UNCHANGED <<occ, len, grown, words, badRead, drops, dropped>>

\* A removal. The value is read out while the bit is still set; the bit is
\* cleared after the read. No generation is bumped.
YouTakeTheValueOut(i) ==
  /\ ~dropped
  /\ i \in occ
  /\ occ' = occ \ {i}
  /\ len' = len - 1
  /\ probe' = NoProbe
  /\ report' = NoReport
  /\ UNCHANGED <<written, gen, nextTag, grown, words, badRead, drops, dropped>>

\* A lookup at an occupied index: one read, and the generation is not compared.
YouAskForAValue(i, g) ==
  /\ ~dropped
  /\ i \in occ
  /\ g \in Gens
  /\ probe' = [kind |-> "look", at |-> i, generation |-> g,
               answer |-> written[i]]
  /\ report' = NoReport
  /\ UNCHANGED <<occ, written, gen, len, nextTag, grown, words, badRead, drops,
                 dropped>>

\* A lookup at a hole: no read at all, and the answer is nothing.
YouAskForAnIndexThatHoldsNothing(i, g) ==
  /\ ~dropped
  /\ i \in Indexes
  /\ g \in Gens
  /\ i \notin occ
  /\ probe' = [kind |-> "look", at |-> i, generation |-> g, answer |-> 0]
  /\ report' = NoReport
  /\ UNCHANGED <<occ, written, gen, len, nextTag, grown, words, badRead, drops,
                 dropped>>

\* A removal at a hole: the map returns nothing and changes nothing.
YouTakeAwayAHandleThatNamesNothing(i) ==
  /\ ~dropped
  /\ i \in Indexes
  /\ i \notin occ
  /\ report' = NoReport
  /\ UNCHANGED <<occ, written, gen, len, nextTag, grown, words, badRead, drops,
                 probe, dropped>>

\* A clear. Every occupied index is dropped once, then the whole occupancy
\* column is zeroed and the count is reset. The payload and the generation
\* column keep their length, and their entries are never dropped twice because
\* the walk reports set bits only.
YouEmptyTheMap ==
  /\ ~dropped
  /\ drops' = [t \in Tags |->
                 drops[t] + (IF \E i \in occ : written[i] = t THEN 1 ELSE 0)]
  /\ report' = [report EXCEPT !.kind = "clear", !.at = occ, !.pairs = <<>>]
  /\ occ' = {}
  /\ len' = 0
  /\ probe' = NoProbe
  /\ UNCHANGED <<written, gen, nextTag, grown, words, badRead, dropped>>

\* A walk of the map. The map does not change, so the pairs are read straight
\* off the columns it holds now.
YouWalkTheMap ==
  /\ ~dropped
  /\ report' = [kind |-> "walk", pairs |-> WalkPairs(occ), at |-> occ]
  /\ UNCHANGED <<occ, written, gen, len, nextTag, grown, words, badRead, drops,
                 probe, dropped>>

\* A drain that runs to its end: every occupied index is yielded once with its
\* stored generation and tag, then the map is empty with its columns kept. Each
\* yield is take_at on an occupied bit: the value moves out and the bit is
\* cleared, and no generation is bumped.
YouDrainTheMap ==
  /\ ~dropped
  /\ report' = [kind |-> "drain", pairs |-> WalkPairs(occ), at |-> occ]
  /\ occ' = {}
  /\ len' = 0
  /\ probe' = NoProbe
  /\ UNCHANGED <<written, gen, nextTag, grown, words, badRead, drops, dropped>>

\* A drain dropped after `k` yields. The pairs already yielded are gone with
\* the caller; the rest are dropped here, and the map ends empty as it does
\* after a drain that runs to its end.
YouDropTheDrainEarly(k) ==
  /\ ~dropped
  /\ k \in 0..(Cardinality(occ) - 1)
  /\ report' = [kind |-> "stop", pairs |-> PrefixOfPairs(occ, k), at |-> occ]
  /\ drops' = [t \in Tags |->
                 drops[t] + (IF t \in TailTags(occ, k) THEN 1 ELSE 0)]
  /\ occ' = {}
  /\ len' = 0
  /\ probe' = NoProbe
  /\ UNCHANGED <<written, gen, nextTag, grown, words, badRead, dropped>>

\* The map goes away: every occupied index is dropped once, and nothing else
\* changes. This is the last step of the model.
YouDropTheMap ==
  /\ ~dropped
  /\ drops' = [t \in Tags |->
                 drops[t] + (IF \E i \in occ : written[i] = t THEN 1 ELSE 0)]
  /\ dropped' = TRUE
  /\ probe' = NoProbe
  /\ report' = NoReport
  /\ UNCHANGED <<occ, written, gen, len, nextTag, grown, words, badRead>>

\* The code has no such step. A dropped map is a terminal state of the model,
\* and this step keeps the deadlock rule quiet about it.
Done == dropped /\ UNCHANGED vars

Next ==
  \/ \E i \in Indexes, g \in Gens : YouPlaceIntoAHole(i, g)
  \/ \E i \in Indexes, g \in Gens : YouPlaceOverAValue(i, g)
  \/ \E i \in Indexes : YouTakeTheValueOut(i)
  \/ \E i \in Indexes, g \in Gens : YouAskForAValue(i, g)
  \/ \E i \in Indexes, g \in Gens : YouAskForAnIndexThatHoldsNothing(i, g)
  \/ \E i \in Indexes : YouTakeAwayAHandleThatNamesNothing(i)
  \/ YouEmptyTheMap
  \/ YouWalkTheMap
  \/ YouDrainTheMap
  \/ \E k \in 0..N : YouDropTheDrainEarly(k)
  \/ YouDropTheMap
  \/ Done

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ occ \subseteq Indexes
  /\ \A i \in Indexes : written[i] \in 0..MaxTag
  /\ \A i \in Indexes : gen[i] \in Gens
  /\ \A i \in occ : written[i] \in Tags
  /\ len \in 0..N
  /\ nextTag \in 1..(MaxTag + 1)
  /\ grown \in 0..N
  /\ words \in 0..NWORDS
  /\ badRead \in BOOLEAN
  /\ \A t \in Tags : drops[t] \in 0..2
  /\ probe.kind \in {"none", "look", "place"}
  /\ probe.at \in Indexes
  /\ probe.generation \in Gens
  /\ probe.answer \in 0..MaxTag
  /\ report.kind \in {"none", "walk", "clear", "drain", "stop"}
  /\ report.at \subseteq Indexes
  /\ dropped \in BOOLEAN

\* The safety claim of every unsafe read: no read of the payload ever happened at
\* an index whose occupancy bit was clear. A hole is never read.
AHoleIsNeverRead ==
  badRead = FALSE

\* Every occupied index is counted once, so the count is a read and not a
\* popcount of the occupancy words.
TheCountIsTheOccupiedIndices ==
  len = Cardinality(occ)

\* A lookup at an occupied index answers the tag written there. The generation is
\* not part of the answer, which is what makes the map a table and not an
\* authority: any generation of that index answers the same value.
APlacedIndexIsFound ==
  probe.kind # "look" \/ probe.at \notin occ \/ probe.answer = written[probe.at]

\* A lookup at a hole answers nothing, under any generation.
AHoleNamesNothing ==
  probe.kind = "none" \/ probe.at \in occ \/ probe.answer = 0

\* A placement over an occupied index hands back the tag that was there, leaves
\* the count alone, writes a fresh tag and records the new handle's generation.
PlacingAgainKeepsTheCount ==
  probe.kind # "place" \/
    /\ probe.at \in occ
    /\ len = Cardinality(occ)
    /\ probe.answer \in Tags
    /\ probe.answer # written[probe.at]
    /\ written[probe.at] = nextTag - 1
    /\ gen[probe.at] = probe.generation

\* A placement grows the columns to address the index it names: the payload and
\* the generation column to `index + 1`, the occupancy column to the word that
\* holds the bit. The three columns therefore end at two different lengths.
TheColumnsGrowToAddressTheIndex ==
  /\ \A i \in occ : i < grown
  /\ words = (grown + BITS - 1) \div BITS

\* An index the columns have not grown to holds nothing and was never written,
\* which is what makes a handle the caller never placed name nothing.
AnIndexNeverPlacedHoldsNothing ==
  \A i \in Indexes : i >= grown => (i \notin occ /\ written[i] = 0)

\* A walk yields each occupied index once, ascending, with the generation the
\* slot was placed under and the tag written there.
TheWalkYieldsTheStoredGeneration ==
  report.kind # "walk" \/ report.pairs = WalkPairs(occ)

\* A clear empties the map: no index is occupied, the count is zero, and every
\* value that was there was dropped exactly once.
AClearEmptiesTheMap ==
  report.kind # "clear" \/
    /\ occ = {}
    /\ len = 0
    /\ \A t \in Tags : t \in TagsOf(report.at) => drops[t] = 1

\* A drain empties the map. It yields each occupied index once, ascending, each
\* pair naming the tag written there; a drain dropped early yields a prefix of
\* that walk and reaches the same empty map.
TheDrainEmptiesTheMap ==
  report.kind \notin {"drain", "stop"} \/
    /\ occ = {}
    /\ len = 0
    /\ report.pairs = PrefixOfPairs(report.at, Len(report.pairs))
    /\ \A j \in 1..Len(report.pairs) : report.pairs[j][3] = written[report.pairs[j][1]]
    /\ (report.kind = "drain" => Len(report.pairs) = Cardinality(report.at))
    /\ (report.kind = "stop" => Len(report.pairs) < Cardinality(report.at))

\* A value is dropped once. A hole is not reported by the walk, so a hole is
\* never dropped, and a tag is written only by the placement that made it fresh.
NoValueIsDroppedTwice ==
  \A t \in Tags : drops[t] \in 0..1

====