---- MODULE DenseMap ----
EXTENDS Integers, FiniteSets, Sequences

\* The side table of values under caller-owned handles of
\* `crates/containers/src/dense_map.rs», at a table small enough for TLC to walk
\* every state.
\*
\* The map holds one dense payload of values, one handle column beside it, and a
\* key-to-position table that is open-addressed, at most half full, probed from
\* the code's own home slot. This proof models the two places a silent defect
\* lives: the backward-shift deletion of `forget», whose `stays» predicate
\* decides whether a key stays reachable, and the swap-remove repair of
\* `remove», which is the only write that keeps a moved handle resolving.
\*
\* A value is its key, so a mis-repair shows as the wrong key at a position. A
\* handle is its index, because the map never reads a generation.
\*
\* Every line but the constants is the line of the code: `insert» with its
\* replacement branch and its push-then-record order, `record» growing the table
\* before it places, `rehash» replaying the old slots in table order, `place» and
\* `slot_of» probing from the same home slot and stepping by the same mask,
\* `forget» with all four branches of `stays», `remove» calling `forget» before
\* the swap-remove and repairing only when the removed position is not the last,
\* `clear», and `drain» as one removal per yield.
\*
\* What it does not model: the generation of a handle, which the map ignores;
\* the bytes of a value, so a replacement is invisible here; the parallel walk;
\* the allocation of the vectors, so a growth that copies is one step.
\*
\* The product of the key and the mix constant is taken modulo 2^64, because the
\* code's `wrapping_mul» is. The high half of that product is the home slot, so
\* the model probes the slots the code probes. The mask and the modulus agree
\* because a table length is a power of two, which `TypeOK» states.

CONSTANTS MIN_SLOTS, KEYS, EMPTY, DRAIN

\* The slot a key probes from, which is the code's
\*
\*   ((key as u64).wrapping_mul(MIX) >> 32) as usize & (len - 1)
\*
\* with MIX the golden-ratio constant 0x9E37_79B9_7F4A_7C15. TLC holds no
\* number above 2^31 - 1, so the 64-bit product cannot be written here and the
\* high word of each key is tabulated instead. The table holds the low six bits
\* of that word, which is the whole of it that a length of 64 or less reads, so
\* `Home» is the code's slot for every length `TypeOK» allows. The five rows
\* are the five keys of the two configs, and the script in the report computed
\* them from the formula above. The mask of the code and the modulus here agree
\* because a length is a power of two.
MixedBits(key) ==
  CASE key = 0  -> 0
    [] key = 1  -> 57
    [] key = 5  -> 31
    [] key = 6  -> 24
    [] key = 16 -> 23

Home(n, key) == (MixedBits(key) % n) + 1

\* The next slot after `slot», wrapping past the last one: the code's
\* `(slot + 1) & mask», with slots counted from one here.
Step(n, slot) == (slot % n) + 1

ASSUME MIN_SLOTS >= 2
ASSUME EMPTY \notin KEYS
ASSUME \A k \in KEYS : k \in 0..1048575  \* 2^20, the index width of a handle
ASSUME DRAIN \in BOOLEAN
ASSUME KEYS \subseteq {0, 1, 5, 6, 16}

\* The values, one key per position.
VARIABLES payload
\* The handle of the value at each position. The repair writes it, so it stays a
\* variable: a column derived from the payload would hide a missed write.
VARIABLES handles
\* Slot to entry. An entry carries its key and that key's position.
VARIABLES table
\* The slot count, which is the length of the table.
VARIABLES tableLen
\* "open" while no drain is live, "draining" while one is, "done" once it stops.
VARIABLES phase
\* The keys a live drain still holds and has not yielded.
VARIABLES toYield

vars == <<payload, handles, table, tableLen, phase, toYield>>

\* A slot holding neither a key nor a position.
EmptyEntry == [key |-> EMPTY, position |-> 0]

Slots == 1..tableLen

Occupied == {s \in Slots : table[s].key # EMPTY}

\* The keys the table holds, which is the set of live keys.
LiveKeys == {table[s].key : s \in Occupied}

\* The keys the handle column names, one per position.
PositionKeys == {handles[i] : i \in 1..Len(payload)}


\* The slot a key occupies in `tbl» of `n» slots, or 0 where no slot on its
\* probe path does. `steps» bounds the walk, which the load factor ends early.
RECURSIVE SlotIn(_, _, _, _, _)
SlotIn(tbl, n, key, slot, steps) ==
  IF steps = 0 THEN 0
  ELSE IF tbl[slot].key = EMPTY THEN 0
  ELSE IF tbl[slot].key = key THEN slot
  ELSE SlotIn(tbl, n, key, Step(n, slot), steps - 1)

FindIn(tbl, n, key) == IF n = 0 THEN 0 ELSE SlotIn(tbl, n, key, Home(n, key), n)

\* The slot the key occupies now, or 0.
FindSlot(key) == FindIn(table, tableLen, key)

\* `place»: the key and its position go to the first empty slot on its path.
RECURSIVE PutIn(_, _, _, _, _, _)
PutIn(tbl, n, key, position, slot, steps) ==
  IF steps = 0 THEN tbl
  ELSE IF tbl[slot].key = EMPTY
    THEN [tbl EXCEPT ![slot] = [key |-> key, position |-> position]]
    ELSE PutIn(tbl, n, key, position, Step(n, slot), steps - 1)

PlaceIn(tbl, n, key, position) ==
  IF n = 0 THEN tbl ELSE PutIn(tbl, n, key, position, Home(n, key), n)

\* `rehash»: every live slot of the old table, in table order, placed into the
\* new one. The order is the promise: the same state rebuilds to the same slots.
RECURSIVE Replay(_, _, _)
Replay(tbl, n, k) ==
  IF k > tableLen THEN tbl
  ELSE IF table[k].key = EMPTY THEN Replay(tbl, n, k + 1)
  ELSE Replay(PlaceIn(tbl, n, table[k].key, table[k].position), n, k + 1)

\* `forget»: the backward shift. Each entry the vacated slot was standing in for
\* moves down into it, and the hole left last is emptied. `stays» is the code's
\* predicate, branch for branch.
RECURSIVE Shift(_, _, _, _)
Shift(tbl, n, hole, next) ==
  IF tbl[next].key = EMPTY THEN [tbl EXCEPT ![hole] = EmptyEntry]
  ELSE
    LET home == Home(n, tbl[next].key)
        stays == IF hole <= next
                 THEN hole < home /\ home <= next
                 ELSE hole < home \/ home <= next
    IN  IF stays
        THEN Shift(tbl, n, hole, Step(n, next))
        ELSE Shift([tbl EXCEPT ![hole] = tbl[next]], n, next, Step(n, next))

Forget(tbl, n, key) ==
  LET hole == FindIn(tbl, n, key)
  IN  IF hole = 0 THEN tbl ELSE Shift(tbl, n, hole, Step(n, hole))

\* `set_position»: the repair of the swap-remove.
SetPositionIn(tbl, n, key, position) ==
  LET slot == FindIn(tbl, n, key)
  IN  IF slot = 0 THEN tbl ELSE [tbl EXCEPT ![slot].position = position]

SetPosition(key, position) == SetPositionIn(table, tableLen, key, position)

Init ==
  /\ payload = <<>>
  /\ handles = <<>>
  /\ table = [s \in 1..0 |-> EmptyEntry]
  /\ tableLen = 0
  /\ phase = "open"
  /\ toYield = {}

\* The slot count after one growth step, which is what `record» asks `rehash»
\* for: MIN_SLOTS from nothing, and twice the length otherwise.
NextSize == IF tableLen = 0 THEN MIN_SLOTS ELSE tableLen * 2

\* `insert» on a key the table does not hold: push the value and the handle,
\* grow the table until it is twice the payload, then place. The growth comes
\* before the placement, so the model reaches no state the code cannot.
AnEntryIsPlacedUnderANewKey ==
  /\ phase # "draining"
  /\ \E key \in KEYS :
       /\ FindSlot(key) = 0
       /\ LET n == Len(payload) + 1
              newLen == IF tableLen >= 2 * n THEN tableLen ELSE NextSize
              rebuilt == IF newLen = tableLen
                         THEN table
                         ELSE Replay([s \in 1..newLen |-> EmptyEntry], newLen, 1)
          IN /\ payload' = Append(payload, key)
             /\ handles' = Append(handles, key)
             /\ tableLen' = newLen
             /\ table' = PlaceIn(rebuilt, newLen, key, n)
  /\ phase' = "open"
  /\ toYield' = {}

\* `insert» on a key the table holds: the value stays where it sits and no
\* position moves. The count and the table are untouched.
AnEntryIsReplacedUnderALiveKey ==
  /\ phase # "draining"
  /\ \E key \in LiveKeys :
       LET p == table[FindSlot(key)].position
       IN  /\ payload' = [payload EXCEPT ![p] = key]
           /\ handles' = [handles EXCEPT ![p] = key]
           /\ UNCHANGED <<table, tableLen>>
  /\ phase' = "open"
  /\ toYield' = {}

\* `remove»: forget the key, swap the last entry into the gap, then repair the
\* moved entry's position when the gap was not already the last position.
AnEntryIsRemoved ==
  /\ phase # "draining"
  /\ \E key \in LiveKeys :
       LET slot == FindSlot(key)
           p == table[slot].position
           n == Len(payload)
           gone == Forget(table, tableLen, key)
           moved == handles[n]
       IN  /\ payload' = [i \in 1..(n - 1) |-> IF i = p THEN payload[n] ELSE payload[i]]
           /\ handles' = [i \in 1..(n - 1) |-> IF i = p THEN handles[n] ELSE handles[i]]
           /\ table' = IF p < n
                      THEN SetPositionIn(gone, tableLen, moved, p)
                      ELSE gone
           /\ UNCHANGED tableLen
  /\ phase' = "open"
  /\ toYield' = {}

\* `clear»: the payload and the handle column empty, every slot emptied, and the
\* length kept.
TheMapIsCleared ==
  /\ phase # "draining"
  /\ payload' = <<>>
  /\ handles' = <<>>
  /\ table' = [s \in 1..tableLen |-> EmptyEntry]
  /\ phase' = "open"
  /\ toYield' = {}
  /\ UNCHANGED tableLen

\* `drain» hands out one removal per yield. `DRAIN» is a constant of the model:
\* with DRAIN = FALSE no drain starts, which keeps the chart inside its budget.
ADrainStarts ==
  /\ DRAIN
  /\ phase # "draining"
  /\ phase' = "draining"
  /\ toYield' = LiveKeys
  /\ UNCHANGED <<payload, handles, table, tableLen>>

\* `Drain::next»: the last handle leaves, with the value it names.
TheDrainYieldsTheLastEntry ==
  /\ phase = "draining"
  /\ Len(payload) > 0
  /\ LET key == handles[Len(payload)]
         n == Len(payload)
         p == table[FindSlot(key)].position
         gone == Forget(table, tableLen, key)
         moved == handles[n]
     IN  /\ payload' = [i \in 1..(n - 1) |-> IF i = p THEN payload[n] ELSE payload[i]]
         /\ handles' = [i \in 1..(n - 1) |-> IF i = p THEN handles[n] ELSE handles[i]]
         /\ table' = IF p < n
                    THEN SetPositionIn(gone, tableLen, moved, p)
                    ELSE gone
         /\ toYield' = toYield \ {key}
  /\ phase' = phase
  /\ UNCHANGED tableLen

\* A drain dropped before it finishes runs the same removals to the end, so it
\* reaches the state the yields reach. The model folds those removals into one
\* step and says so in the report.
TheDrainIsDroppedEarly ==
  /\ phase = "draining"
  /\ phase' = "done"
  /\ payload' = <<>>
  /\ handles' = <<>>
  /\ table' = [s \in 1..tableLen |-> EmptyEntry]
  /\ toYield' = {}
  /\ UNCHANGED tableLen

\* `Drain::next» reports None once the map holds nothing.
TheDrainStops ==
  /\ phase = "draining"
  /\ Len(payload) = 0
  /\ phase' = "done"
  /\ UNCHANGED <<payload, handles, table, tableLen, toYield>>

Next == AnEntryIsPlacedUnderANewKey \/ AnEntryIsReplacedUnderALiveKey
        \/ AnEntryIsRemoved \/ TheMapIsCleared \/ ADrainStarts
        \/ TheDrainYieldsTheLastEntry \/ TheDrainIsDroppedEarly
        \/ TheDrainStops

Spec == Init /\ [][Next]_vars


\* The table length is zero or a power of two of at least MIN_SLOTS, which is
\* what makes the mask of the code and the modulus of Home agree. The payload
\* and the handle column are the same length, and every stored position is a
\* position of the payload.
TypeOK ==
  /\ \/ tableLen = 0
     \/ tableLen >= MIN_SLOTS /\ \E j \in 0..3 : tableLen = MIN_SLOTS * 2^j
  /\ Len(handles) = Len(payload)
  /\ \A i \in 1..Len(payload) : payload[i] \in KEYS
  /\ \A s \in Slots :
       /\ table[s].key \in KEYS \union {EMPTY}
       /\ table[s].position \in 0..Len(payload)
  /\ phase \in {"open", "draining", "done"}
  /\ toYield \subseteq KEYS

\* A non-empty table has at least twice as many slots as entries, which is what
\* ends the probe of `slot_of» and the walk of `place».
TheTableIsAtMostHalfFull ==
  tableLen = 0 \/ 2 * Cardinality(Occupied) <= tableLen

\* The rule `forget» exists for: the probe path from a key's home slot meets
\* that key before it meets an empty slot, so no live key is stranded.
EveryLiveKeyIsReachable ==
  \A k \in LiveKeys : FindSlot(k) # 0

\* Every occupied slot names a position of the payload, the handle column at
\* that position carries that key, no two slots hold one key, and no two slots
\* name one position.
TheTableAgreesWithThePayload ==
  /\ \A s \in Occupied :
       /\ table[s].position \in 1..Len(payload)
       /\ handles[table[s].position] = table[s].key
  /\ \A s1, s2 \in Occupied : table[s1].key = table[s2].key => s1 = s2
  /\ \A s1, s2 \in Occupied : table[s1].position = table[s2].position => s1 = s2

\* The count is the number of occupied slots, so `len» is a read.
TheCountIsTheLiveKeys ==
  Len(payload) = Cardinality(Occupied)

\* A live key is named by the handle at its position, so a handle resolves to the
\* value it placed, whatever generation it carries.
TheHandleNamesTheKeyItWasPlacedUnder ==
  \A i \in 1..Len(payload) :
    FindSlot(handles[i]) # 0 /\ table[FindSlot(handles[i])].position = i

\* A live key names one position, so a second placement under a live key takes
\* no new position and leaves the count alone.
PlacingUnderALiveKeyKeepsThePosition ==
  \A k \in LiveKeys : Cardinality({i \in 1..Len(payload) : handles[i] = k}) = 1

\* The positions are exactly the positions of the payload: the gap of a removal
\* is closed and the moved entry's slot names its new home.
TheGapIsClosedAndEveryPositionIsNamed ==
  {table[s].position : s \in Occupied} = 1..Len(payload)

\* Growth is by doubling from MIN_SLOTS, and a table that holds an entry is
\* never smaller than twice the payload. The code never shrinks a table, so a
\* table larger than the entries need is a state this rule allows.
GrowthDoublesTheTable ==
  /\ tableLen = 0 \/ \E j \in 0..3 : tableLen = MIN_SLOTS * 2^j
  /\ (Len(payload) > 0 => tableLen >= 2 * Len(payload))

\* A cleared map holds nothing and names no slot.
AClearEmptiesTheTable ==
  Len(payload) = 0 <=> Occupied = {}

\* While a drain is live, the keys it has not yielded are exactly the live keys,
\* so no entry leaves the map without being yielded. Once it stops, the map is
\* empty and every slot is empty.
TheDrainEmptiesTheMap ==
  /\ (phase = "draining" => toYield = LiveKeys)
  /\ (phase = "done" => Len(payload) = 0 /\ Occupied = {})

====
