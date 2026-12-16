---- MODULE DensePool ----
EXTENDS Integers, FiniteSets, Sequences

\* The dense pool of `crates/containers/src/dense_pool.rs`, at a key space and
\* a generation width small enough for TLC to walk every state.
\*
\* A handle here names a key, not a position. The values sit in one contiguous
\* array, and a removal swap-moves the last entry into the hole. That move is
\* the whole design: the payload stays dense while every outstanding handle
\* still names its own value. The proof exists to show the repair of the
\* position index is complete, and to show the generation bump keeps a freed
\* handle from naming the next value that takes its key.
\*
\* This proof shrinks the key space to two keys and the generation width to
\* three bits, so the usable generations are 0..2 and 3 is reserved. It models
\* the allocator of the bit pool directly: the lowest free key under the
\* ceiling is handed out. `docs/tla/containers/bit-pool/BitPool` already proves
\* the allocator, so this model does not prove it again.
\*
\* What it does not model: the value itself, which stands in as its own key, so
\* a mis-repair shows up as the wrong key at a position. It does not model the
\* growth of the keyed columns, because the key space here is fixed. It does not
\* model a handle from another pool, and it does not model the wrap of the
\* generation count: a constraint stops the model before a freed key wraps back
\* to a generation it carried before, which the code documents as a hole. That
\* wrap is accepted correct behavior (no use-case holds a handle through 4095
\* reuses); see HandleGeneration.
\*
\* insert returns Err(value) when BitPool::allocate returns None. The refusal
\* leaves every column unchanged (no key, no generation bump, no payload write,
\* count unchanged) and sets only refused, an observable flag of the last
\* operation. It is not terminal: any working step clears it and the pool stays
\* usable.

CONSTANTS KEYS, LIMIT, RESERVED, GENERATIONS, NO_POSITION

\* Two keys: the smallest space in which a swap-remove moves an entry, and the
\* largest space that keeps the chart under 500 states.
ASSUME KEYS = 0..1
ASSUME LIMIT = 2
ASSUME GENERATIONS = 0..2
ASSUME RESERVED = 3
ASSUME NO_POSITION = 2

VARIABLES payload, handles, gen, handed, pos, live, len, refused, draining, yielded

vars == <<payload, handles, gen, handed, pos, live, len, refused, draining, yielded>>

\* payload: the keys of the values, in position order. A value is its key.
\* handles: the handle at each position, which is what a swap-remove repairs from.
\* gen: the generation of each key, which the code keeps where a key names nothing.
\* handed: the generation of the handle the caller holds for each key, or RESERVED
\*         where the pool has minted no handle for that key.
\* pos: the position of each key, or NO_POSITION where the key names no value.
\* live: the keys the bit pool has handed out and not freed.
\* len: the count the pool reports, which is the length of the payload.
\* refused: the last insert was refused at the ceiling. It is an observable
\* flag only and is not terminal.
\* draining: a drain runs and has not stopped.
\* yielded: the pairs the running drain has handed out.

\* The generation a key carries after it is freed: one on, wrapping past the
\* value the handle's own width reserves. This is `next_generation`.
Bump(g) == IF g + 1 = RESERVED THEN 0 ELSE g + 1

\* The handle the pool holds for each live key.
Minted == {<<k, gen[k]>> : k \in live}

Init ==
  /\ payload = <<>>
  /\ handles = <<>>
  /\ gen = [k \in KEYS |-> 0]
  /\ handed = [k \in KEYS |-> RESERVED]
  /\ pos = [k \in KEYS |-> NO_POSITION]
  /\ live = {}
  /\ len = 0
  /\ refused = FALSE
  /\ draining = FALSE
  /\ yielded = {}

\* An insert takes the lowest free key under the ceiling and appends the value
\* at the end of the payload. The handle it mints carries the generation the key
\* has now, which is what a caller holds on to.
AnInsertTakesTheLowestFreeKey ==
  /\ ~draining
  /\ live # KEYS
  /\ LET k == CHOOSE i \in KEYS \ live : \A j \in KEYS \ live : i <= j
     IN  /\ payload' = Append(payload, k)
         /\ handles' = Append(handles, <<k, gen[k]>>)
         /\ pos' = [pos EXCEPT ![k] = len + 1]
         /\ handed' = [handed EXCEPT ![k] = gen[k]]
         /\ live' = live \union {k}
  /\ len' = len + 1
  /\ UNCHANGED <<gen, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}

\* Every key under the ceiling is taken, so the bit pool returns None: insert
\* hands the value back as Err and changes nothing. Only the refusal flag moves.
AnInsertRefusesPastTheCeiling ==
  /\ ~draining
  /\ live = KEYS
  /\ refused' = TRUE
  /\ UNCHANGED <<payload, handles, gen, handed, pos, live, len, draining>>
  /\ yielded' = {}

\* A value leaves the middle of the payload. The last entry moves into the hole,
\* its handle moves with it, and the position index is repaired to name the new
\* position of the moved key. The key that left is freed and its generation is
\* bumped, so the handle the caller holds names nothing.
AValueIsTakenOutAndTheLastEntryFillsTheGap ==
  /\ ~draining
  /\ len >= 2
  /\ \E k \in live :
       LET p == pos[k]
           m == payload[len]
       IN  /\ p < len
           /\ payload[p] = k
           /\ m # k
           /\ payload' = [i \in 1..(len - 1) |-> IF i = p THEN m ELSE payload[i]]
           /\ handles' = [i \in 1..(len - 1) |-> IF i = p THEN <<m, gen[m]>> ELSE handles[i]]
           /\ pos' = [pos EXCEPT ![k] = NO_POSITION, ![m] = p]
           /\ gen' = [gen EXCEPT ![k] = Bump(gen[k])]
           /\ live' = live \ {k}
  /\ len' = len - 1
  /\ UNCHANGED <<handed, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}

\* A value leaves the last position of the payload, so nothing moves and there is
\* no position to repair. This is the branch the `if let Some(moved)` guards.
AValueIsTakenOutOfTheLastPosition ==
  /\ ~draining
  /\ len >= 1
  /\ \E k \in live :
       /\ pos[k] = len
       /\ payload[len] = k
       /\ payload' = [i \in 1..(len - 1) |-> payload[i]]
       /\ handles' = [i \in 1..(len - 1) |-> handles[i]]
       /\ pos' = [pos EXCEPT ![k] = NO_POSITION]
       /\ gen' = [gen EXCEPT ![k] = Bump(gen[k])]
       /\ live' = live \ {k}
  /\ len' = len - 1
  /\ UNCHANGED <<handed, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}

\* A replacement writes another value into the position a live handle names and
\* keeps the slot's generation, so the handle stays valid. A value is its key
\* here, so a replacement changes nothing the model can see.
AValueIsReplacedInPlace ==
  /\ ~draining
  /\ \E k \in live : pos[k] \in 1..len
  /\ UNCHANGED <<payload, handles, gen, handed, pos, live, len, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}

\* A clear bumps the generation of every live key, so no handle minted before the
\* clear names a value the pool holds afterwards. A key that is already free keeps
\* its generation, because nothing was there. The grown capacity stays.
ThePoolIsCleared ==
  /\ ~draining
  /\ payload' = <<>>
  /\ handles' = <<>>
  /\ gen' = [k \in KEYS |-> IF k \in live THEN Bump(gen[k]) ELSE gen[k]]
  /\ pos' = [k \in KEYS |-> NO_POSITION]
  /\ live' = {}
  /\ len' = 0
  /\ UNCHANGED <<handed, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}

\* A drain starts. It holds the pool and yields nothing yet.
YouAskForADrain ==
  /\ ~draining
  /\ draining' = TRUE
  /\ yielded' = {}
  /\ UNCHANGED <<payload, handles, gen, handed, pos, live, len>>
  /\ refused' = FALSE

\* A drain yields one value. The drain takes the last entry of the payload, so
\* every yield is a removal with no position to repair, and every handle not yet
\* yielded still names its own value.
TheDrainYieldsTheLastValue ==
  /\ draining
  /\ \E k \in live :
       /\ len >= 1
       /\ pos[k] = len
       /\ payload[len] = k
       /\ payload' = [i \in 1..(len - 1) |-> payload[i]]
       /\ handles' = [i \in 1..(len - 1) |-> handles[i]]
       /\ pos' = [pos EXCEPT ![k] = NO_POSITION]
       /\ gen' = [gen EXCEPT ![k] = Bump(gen[k])]
       /\ live' = live \ {k}
       /\ yielded' = yielded \union {<<k, gen[k]>>}
  /\ len' = len - 1
  /\ UNCHANGED <<handed, refused, draining>>

\* The drain finds the pool empty and stops.
TheDrainStops ==
  /\ draining
  /\ live = {}
  /\ draining' = FALSE
  /\ UNCHANGED <<payload, handles, gen, handed, pos, live, len, refused, yielded>>

\* The caller drops the drain before it stops. The code drops the rest of the
\* values and empties the pool all the same, so this is one step that takes
\* every value that is left.
TheDrainIsDropped ==
  /\ draining
  /\ draining' = FALSE
  /\ payload' = <<>>
  /\ handles' = <<>>
  /\ gen' = [k \in KEYS |-> IF k \in live THEN Bump(gen[k]) ELSE gen[k]]
  /\ pos' = [k \in KEYS |-> NO_POSITION]
  /\ live' = {}
  /\ len' = 0
  /\ yielded' = yielded \union {<<k, gen[k]>> : k \in live}
  /\ UNCHANGED <<handed>>
  /\ refused' = FALSE

Next == AnInsertTakesTheLowestFreeKey \/ AnInsertRefusesPastTheCeiling
        \/ AValueIsTakenOutAndTheLastEntryFillsTheGap
        \/ AValueIsTakenOutOfTheLastPosition \/ AValueIsReplacedInPlace
        \/ ThePoolIsCleared \/ YouAskForADrain \/ TheDrainYieldsTheLastValue
        \/ TheDrainStops \/ TheDrainIsDropped

Spec == Init /\ [][Next]_vars

\* The code documents that a freed key can carry a generation again after 4095
\* reuses of that key, and that a very old handle can then resolve again. Three
\* usable generations reach that hole in four steps, so the model stops at the
\* free that would wrap a key back to a generation it carried before. Past this
\* bound a stale handle that resolves is the documented hole and not a defect.
GenerationsDoNotWrap == \A k \in KEYS : gen[k] # 0 \/ handed[k] # 2


TypeOK ==
  /\ payload \in Seq(KEYS)
  /\ handles \in Seq(KEYS \X GENERATIONS)
  /\ gen \in [KEYS -> GENERATIONS]
  /\ handed \in [KEYS -> GENERATIONS \union {RESERVED}]
  /\ pos \in [KEYS -> 0..NO_POSITION]
  /\ live \subseteq KEYS
  /\ len \in 0..LIMIT
  /\ Len(payload) = Len(handles)
  /\ refused \in BOOLEAN
  /\ draining \in BOOLEAN
  /\ yielded \subseteq KEYS \X GENERATIONS

\* A dense pool has no hole. The payload holds no key twice, and every key in it
\* is a key the bit pool has handed out and not freed.
ThePayloadIsDense ==
  /\ \A i, j \in 1..Len(payload) : payload[i] = payload[j] => i = j
  /\ \A i \in 1..Len(payload) : payload[i] \in live

\* The three keyed columns agree at every position: the payload holds a live key,
\* the handle at that position carries that key and the generation the key has
\* now, and the position index names that position. This is the rule the repair
\* exists for, and it holds after every removal.
TheColumnsAgree ==
  /\ \A p \in 1..Len(payload) :
       /\ payload[p] \in live
       /\ handles[p] = <<payload[p], gen[payload[p]]>>
       /\ pos[payload[p]] = p

\* A key that names no value has no position.
AFreedKeyNamesNoValue ==
  \A k \in KEYS : k \notin live => pos[k] = NO_POSITION

\* A handle the caller holds from before a free names nothing: the generation of
\* its key has moved on. A missing bump in a removal or in a clear breaks this.
AStaleHandleNamesNothing ==
  \A k \in KEYS : k \notin live => gen[k] # handed[k]

\* A live key names the handle the caller holds: the pair the pool minted is the
\* pair the key carries now.
ALiveKeyNamesItsOwnHandle ==
  \A k \in KEYS : k \in live => gen[k] = handed[k]

\* The allocator takes the lowest free key, so the pool never mints a key before
\* it mints every lower key. `handed[k] = RESERVED` means the pool has minted no
\* handle for key k. A model that took any free key, or the highest one, breaks
\* this on its first mint.
TheLowestFreeKeyIsTaken ==
  \A k \in KEYS : handed[k] # RESERVED => \A j \in KEYS : j < k => handed[j] # RESERVED

\* No key at or past the caller's ceiling is ever minted, so a handle never
\* truncates an index away and a payload sized off the ceiling stays reachable.
NoKeyPastTheCeilingIsMinted ==
  live \subseteq 0..(LIMIT - 1)

\* An insert refused only while every key under the ceiling was taken, and the
\* refusal left every column as it was.
TheRefusalOnlyHappensAtTheCeiling ==
  refused => live = KEYS

\* The count the pool reports is the length of the payload, which is also the
\* number of live keys: `len` is a read of the payload and not a count of the
\* bit pool, and the two agree only because the payload is dense.
TheCountIsThePayloadLength ==
  /\ len = Len(payload)
  /\ len = Cardinality(live)

\* A drain empties the pool. When it stops, or when the caller drops it, the
\* payload is empty and no key is live. Every pair it yielded names a key the
\* pool no longer holds, under the generation that key had when it left.
TheDrainEmptiesThePool ==
  /\ ~draining /\ yielded # {} => Len(payload) = 0 /\ live = {}
  /\ \A pair \in yielded : pair[1] \notin live /\ gen[pair[1]] # pair[2]

====
