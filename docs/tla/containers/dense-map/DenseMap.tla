---- MODULE DenseMap ----
EXTENDS Integers, FiniteSets, Sequences

\* The side table of values under caller-owned handles of
\* `crates/containers/src/dense_map.rs`, at a key space small enough for TLC
\* to walk every state.
\*
\* The map uses the dense layout without a generation column: one dense payload
\* of values, one handle column beside it, and a positions column indexed by
\* handle.index() with NO_POSITION where the key names no value. There is no
\* hash table, no probe, no rehash and no load factor. Lookup is one indexed
\* read of the positions column; the generation of the handle is recorded and
\* never checked on lookup, remove or insert.
\*
\* Every line but the constants is the line of the code: `insert` replaces the
\* value and handle in place under an occupied key and returns the old value,
\* and appends to the payload end under a new key and records the position;
\* `remove` swap-moves the last entry into the gap and repairs the moved handle's
\* position; `clear` empties the payload and handles and fills positions with
\* NO_POSITION; `drain` yields by taking the last position, so each yield is a
\* removal with no gap to close; dropping the drain early empties the map.
\*
\* What it does not model: the bytes of a value, so a value is a fresh tag per
\* placement and a displaced or removed value is visible as the tag the caller
\* got back; the allocation of the vectors, so a column grows to index + 1 in
\* one step; allocation failure or OOM, so insert never fails (there is no
\* ceiling and no refusal path here); the borrow checker; and handle
\* truncation in `from_parts`, because every index here fits the field.
\* Generation wrap is accepted behavior and belongs to HandleGeneration.

CONSTANTS N, GEN, NO_POSITION, MaxTag, DRAIN

\* The indices a handle can carry, which is the address space of the map.
Indexes == 0..(N - 1)

\* The generations a caller could place. A map records them and never checks
\* them, so the proof checks lookups under every generation alike.
Gens == 0..(GEN - 1)

\* The tags a placement can write. Tag 0 is not a value: it is the answer "no
\* value".
Tags == 1..MaxTag

\* Every handle a caller can supply.
Handles == {<<i, g>> : i \in Indexes, g \in Gens}

ASSUME N > 0
ASSUME GEN > 0
ASSUME MaxTag > 0
ASSUME NO_POSITION = 0
ASSUME DRAIN \in BOOLEAN

VARIABLES payload, handles, positions, nextTag, gone, yielded, phase, probe

vars == <<payload, handles, positions, nextTag, gone, yielded, phase, probe>>

\* payload: the tags of the values, in position order. A value is its tag.
\* handles: the handle of the value at each position.
\* positions: the position of each key, or NO_POSITION where the key names no
\*   value. It is indexed by handle.index() and grows to index + 1 in the code.
\* nextTag: the tag the next placement writes.
\* gone: how many times each tag left the map: returned by a replacement or a
\*   removal, dropped by a clear or a dropped drain, or yielded by a drain.
\* yielded: the pairs the running drain has handed the caller.
\* phase: "open", "draining" while a drain holds the map, "done" after one ends.
\* probe: the last insert, remove or lookup and the answer it gave.

NoProbe == [kind |-> "none", at |-> 0, generation |-> 0, answer |-> 0]

\* The keys the handles column names, which is the set of live keys.
LiveKeys == {handles[p][1] : p \in 1..Len(handles)}

\* The tags the payload holds now.
LiveTags == {payload[p] : p \in 1..Len(payload)}

Init ==
  /\ payload = <<>>
  /\ handles = <<>>
  /\ positions = [i \in Indexes |-> NO_POSITION]
  /\ nextTag = 1
  /\ gone = [t \in Tags |-> 0]
  /\ yielded = {}
  /\ phase = "open"
  /\ probe = NoProbe

\* `insert` under a key that names no value: the columns grow to index + 1,
\* the tag is appended at the payload end and its position is recorded. The
\* handle is stored as the caller gave it. There is no ceiling, so the insert
\* never fails. The guard on nextTag is the model's finite tag supply, not a
\* refusal of the map.
AnEntryIsPlacedUnderANewKey(i, g) ==
  /\ phase # "draining"
  /\ nextTag \in Tags
  /\ i \in Indexes
  /\ g \in Gens
  /\ i \notin LiveKeys
  /\ LET n == Len(payload) + 1
     IN  /\ payload' = Append(payload, nextTag)
         /\ handles' = Append(handles, <<i, g>>)
         /\ positions' = [positions EXCEPT ![i] = n]
  /\ nextTag' = nextTag + 1
  /\ probe' = [kind |-> "insert", at |-> i, generation |-> g, answer |-> 0]
  /\ yielded' = {}
  /\ phase' = "open"
  /\ UNCHANGED gone

\* `insert` under a key that names a value: the value and the handle are
\* replaced in place and the old value is returned. The position, the count and
\* the positions column stay where they were.
AnEntryIsReplacedUnderALiveKey(i, g) ==
  /\ phase # "draining"
  /\ nextTag \in Tags
  /\ i \in Indexes
  /\ g \in Gens
  /\ i \in LiveKeys
  /\ LET p == positions[i]
     IN  /\ payload' = [payload EXCEPT ![p] = nextTag]
         /\ handles' = [handles EXCEPT ![p] = <<i, g>>]
         /\ probe' = [kind |-> "insert", at |-> i, generation |-> g,
                      answer |-> payload[p]]
  /\ nextTag' = nextTag + 1
  /\ gone' = [gone EXCEPT ![payload[positions[i]]] =
                 gone[payload[positions[i]]] + 1]
  /\ yielded' = {}
  /\ phase' = "open"
  /\ UNCHANGED positions

\* `remove` of a key that names a value: the last entry moves into the gap,
\* its position is repaired, the removed key gets NO_POSITION, and the value is
\* returned. The generation of the handle is not checked: a handle names the
\* value at its index.
AnEntryIsRemoved(i, g) ==
  /\ phase # "draining"
  /\ i \in Indexes
  /\ g \in Gens
  /\ i \in LiveKeys
  /\ LET p == positions[i]
         n == Len(payload)
         movedKey == handles[n][1]
         removed == payload[p]
     IN  /\ payload' = [j \in 1..(n - 1) |->
                          IF j = p THEN payload[n] ELSE payload[j]]
         /\ handles' = [j \in 1..(n - 1) |->
                          IF j = p THEN handles[n] ELSE handles[j]]
         /\ positions' = IF p < n
                         THEN [positions EXCEPT ![i] = NO_POSITION,
                                                ![movedKey] = p]
                         ELSE [positions EXCEPT ![i] = NO_POSITION]
         /\ gone' = [gone EXCEPT ![removed] = gone[removed] + 1]
         /\ probe' = [kind |-> "remove", at |-> i, generation |-> g,
                      answer |-> removed]
  /\ yielded' = {}
  /\ phase' = "open"
  /\ UNCHANGED nextTag

\* `remove` of a handle whose index names no value: the map returns nothing
\* and changes nothing.
ARemovalOfAnIndexThatHoldsNothing(i, g) ==
  /\ phase # "draining"
  /\ i \in Indexes
  /\ g \in Gens
  /\ i \notin LiveKeys
  /\ probe' = [kind |-> "remove", at |-> i, generation |-> g, answer |-> 0]
  /\ yielded' = {}
  /\ phase' = "open"
  /\ UNCHANGED <<payload, handles, positions, nextTag, gone>>

\* `get` or `get_mut` at an occupied index: the value is the payload entry
\* at the position the index names, whatever generation the handle carries.
YouAskForAValue(i, g) ==
  /\ phase # "draining"
  /\ i \in Indexes
  /\ g \in Gens
  /\ i \in LiveKeys
  /\ probe' = [kind |-> "look", at |-> i, generation |-> g,
               answer |-> payload[positions[i]]]
  /\ yielded' = {}
  /\ phase' = "open"
  /\ UNCHANGED <<payload, handles, positions, nextTag, gone>>

\* `get` or `get_mut` at a hole: the answer is nothing.
YouAskForAnIndexThatHoldsNothing(i, g) ==
  /\ phase # "draining"
  /\ i \in Indexes
  /\ g \in Gens
  /\ i \notin LiveKeys
  /\ probe' = [kind |-> "look", at |-> i, generation |-> g, answer |-> 0]
  /\ yielded' = {}
  /\ phase' = "open"
  /\ UNCHANGED <<payload, handles, positions, nextTag, gone>>

\* `clear`: the payload and the handle column empty, every position becomes
\* NO_POSITION, and every value the map held is dropped once.
TheMapIsCleared ==
  /\ phase # "draining"
  /\ payload' = <<>>
  /\ handles' = <<>>
  /\ positions' = [i \in Indexes |-> NO_POSITION]
  /\ gone' = [t \in Tags |->
                 gone[t] + (IF \E p \in 1..Len(payload) : payload[p] = t
                            THEN 1 ELSE 0)]
  /\ probe' = NoProbe
  /\ yielded' = {}
  /\ phase' = "open"
  /\ UNCHANGED nextTag

\* `drain` starts. DRAIN is a constant of the model: with DRAIN = FALSE no
\* drain starts, which keeps the chart inside its budget.
ADrainStarts ==
  /\ DRAIN
  /\ phase # "draining"
  /\ phase' = "draining"
  /\ yielded' = {}
  /\ probe' = NoProbe
  /\ UNCHANGED <<payload, handles, positions, nextTag, gone>>

\* `Drain::next`: take the last position. The entry there leaves with its
\* handle, its position becomes NO_POSITION, and no gap opens because the last
\* position has nothing after it to repair.
TheDrainYieldsTheLastValue ==
  /\ phase = "draining"
  /\ Len(payload) > 0
  /\ LET n == Len(payload)
         h == handles[n]
         tag == payload[n]
     IN  /\ payload' = [j \in 1..(n - 1) |-> payload[j]]
         /\ handles' = [j \in 1..(n - 1) |-> handles[j]]
         /\ positions' = [positions EXCEPT ![h[1]] = NO_POSITION]
         /\ gone' = [gone EXCEPT ![tag] = gone[tag] + 1]
         /\ yielded' = yielded \union {<<h, tag>>}
  /\ phase' = "draining"
  /\ probe' = NoProbe
  /\ UNCHANGED nextTag

\* Dropping the drain before it stops drops the remaining values and empties
\* the map.
TheDrainIsDroppedEarly ==
  /\ phase = "draining"
  /\ phase' = "done"
  /\ payload' = <<>>
  /\ handles' = <<>>
  /\ positions' = [i \in Indexes |-> NO_POSITION]
  /\ gone' = [t \in Tags |->
                 gone[t] + (IF \E p \in 1..Len(payload) : payload[p] = t
                            THEN 1 ELSE 0)]
  /\ probe' = NoProbe
  /\ UNCHANGED <<nextTag, yielded>>

\* `Drain::next` reports None once the map holds nothing and the drain stops.
TheDrainStops ==
  /\ phase = "draining"
  /\ Len(payload) = 0
  /\ phase' = "done"
  /\ UNCHANGED <<payload, handles, positions, nextTag, gone, yielded, probe>>

Next == (\E i \in Indexes, g \in Gens : AnEntryIsPlacedUnderANewKey(i, g))
        \/ (\E i \in Indexes, g \in Gens : AnEntryIsReplacedUnderALiveKey(i, g))
        \/ (\E i \in Indexes, g \in Gens : AnEntryIsRemoved(i, g))
        \/ (\E i \in Indexes, g \in Gens : ARemovalOfAnIndexThatHoldsNothing(i, g))
        \/ (\E i \in Indexes, g \in Gens : YouAskForAValue(i, g))
        \/ (\E i \in Indexes, g \in Gens : YouAskForAnIndexThatHoldsNothing(i, g))
        \/ TheMapIsCleared \/ ADrainStarts
        \/ TheDrainYieldsTheLastValue \/ TheDrainIsDroppedEarly
        \/ TheDrainStops

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ \A p \in 1..Len(payload) : payload[p] \in Tags
  /\ \A p \in 1..Len(handles) : handles[p] \in Handles
  /\ Len(handles) = Len(payload)
  /\ \A i \in Indexes : positions[i] \in 0..N
  /\ nextTag \in 1..(MaxTag + 1)
  /\ \A t \in Tags : gone[t] \in 0..2
  /\ yielded \subseteq Handles \X Tags
  /\ phase \in {"open", "draining", "done"}
  /\ probe.kind \in {"none", "insert", "remove", "look"}
  /\ probe.at \in Indexes
  /\ probe.generation \in Gens
  /\ probe.answer \in 0..MaxTag

\* The payload is dense: no tag appears twice and no key appears twice in the
\* handle column.
ThePayloadIsDense ==
  /\ \A a, b \in 1..Len(payload) : payload[a] = payload[b] => a = b
  /\ \A a, b \in 1..Len(handles) : handles[a][1] = handles[b][1] => a = b

\* The positions column agrees with the handle column at every position, and a
\* key with no value has NO_POSITION.
TheColumnsAgree ==
  /\ \A p \in 1..Len(handles) : positions[handles[p][1]] = p
  /\ \A i \in Indexes :
       positions[i] # NO_POSITION =>
         /\ positions[i] \in 1..Len(handles)
         /\ handles[positions[i]][1] = i
  /\ \A i \in Indexes : i \notin LiveKeys => positions[i] = NO_POSITION

\* A live handle names its own value: the handle at the position the index
\* names carries that index, and the payload there holds the value.
AHandleNamesItsOwnValue ==
  \A p \in 1..Len(handles) :
    /\ positions[handles[p][1]] = p
    /\ payload[p] \in Tags

\* The count is the length of the payload, the handle column and the live keys.
TheCountIsThePayloadLength ==
  /\ Len(payload) = Len(handles)
  /\ Len(payload) = Cardinality(LiveKeys)

\* An empty map has no handle and no position.
AnEmptyMapNamesNoPosition ==
  Len(payload) = 0 => handles = <<>> /\ \A i \in Indexes : positions[i] = NO_POSITION

\* A lookup at a live index answers the value stored there under any
\* generation the handle carries; the map never compares the generation.
ALookupIgnoresTheGeneration ==
  probe.kind # "look" \/
    (probe.answer = (IF probe.at \in LiveKeys
                     THEN payload[positions[probe.at]]
                     ELSE 0))

\* A lookup at a hole answers nothing.
ALookupAtAHoleAnswersNothing ==
  probe.kind # "look" \/ probe.at \in LiveKeys \/ probe.answer = 0

\* A placement under a key stores the handle the caller supplied.
ThePlacedHandleIsStored ==
  probe.kind # "insert" \/
    handles[positions[probe.at]] = <<probe.at, probe.generation>>

\* A placement under a new key answers nothing and writes a fresh tag; a
\* placement under a live key answers the tag it displaced and writes a fresh
\* tag in its place.
APlacementAnswersTheDisplacedValue ==
  probe.kind # "insert" \/
    /\ payload[positions[probe.at]] = nextTag - 1
    /\ (probe.answer = 0
        => probe.at \in LiveKeys)
    /\ (probe.answer # 0
        => /\ probe.answer \in Tags
           /\ probe.answer \notin LiveTags
           /\ gone[probe.answer] = 1)

\* A removal answers the value it took: the tag is no longer live and left
\* exactly once, or the answer is nothing for an index that held no value.
ARemovalAnswersTheRemovedValue ==
  probe.kind # "remove" \/
    /\ probe.at \notin LiveKeys
    /\ (probe.answer = 0
        \/ (probe.answer \in Tags
            /\ probe.answer \notin LiveTags
            /\ gone[probe.answer] = 1))

\* A value leaves once: no tag is counted twice, a live tag has not left, and
\* every tag written so far is either live or has left once.
NoValueIsDroppedTwice ==
  /\ \A t \in Tags : gone[t] <= 1
  /\ \A t \in LiveTags : gone[t] = 0
  /\ \A t \in Tags : t < nextTag => (gone[t] = 1 \/ t \in LiveTags)

\* A drain yields each entry once, with the handle that named it, and leaves
\* the map empty when it stops or is dropped.
TheDrainYieldsEachEntryOnce ==
  /\ \A pair \in yielded :
       /\ pair[2] \in Tags
       /\ gone[pair[2]] = 1
       /\ pair[2] \notin LiveTags
       /\ pair[1][1] \notin LiveKeys
  /\ Cardinality({pair[2] : pair \in yielded}) = Cardinality(yielded)

TheDrainEmptiesTheMap ==
  /\ phase = "done" =>
       /\ Len(payload) = 0
       /\ handles = <<>>
       /\ \A i \in Indexes : positions[i] = NO_POSITION
  /\ \A pair \in yielded : pair[2] \in Tags

====
