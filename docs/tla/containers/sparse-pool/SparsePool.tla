---- MODULE SparsePool ----
EXTENDS Integers, FiniteSets

\* The sparse pool of `crates/containers/src/sparse_pool.rs`, at two slots and a
\* generation width of two usable values.
\*
\* A slot is occupied, and then its cell holds a value. A slot is a hole, and
\* then its cell holds nothing. The occupancy bits sit in a bit pool, the values
\* in a `MaybeUninit` column, and the generations in a column that stays
\* live at a hole. This proof states the claim that every `unsafe` block of the
\* module rests on: the bit is set exactly where a value is live. It also states
\* that the generation bump of `remove`, of `clear` and of the drain keeps a
\* freed handle from naming whatever the slot is given next.
\*
\* This proof shrinks the slot space to two slots and the generation to the
\* values 0, 1 and 2, with 3 reserved. TLC then walks every state, and the wrap
\* of the generation count stays out of the model, so a stale handle that
\* resolves is always a defect. Generation wrap past the reserved value is
\* accepted correct behavior in the code (no use-case holds a handle through
\* 4095 reuses); it is documented in HandleGeneration. The ceiling is a
\* constant: the main config sets it at the slot space, and a second config
\* sets it at one slot, so the refusal path is reachable while a slot above the
\* ceiling is free.
\*
\* insert returns Err(value) when BitPool::allocate returns None: the pool state
\* is completely unchanged (no slot, no generation bump, no payload write,
\* length unchanged). The refusal step leaves every container column untouched
\* and sets only refused, an observable flag of the last operation. It is not
\* terminal: the next working step clears it and frees, inserts, clears and
\* drains still work. BitPool.tla proves that the two-level scan finds the
\* lowest free slot or refuses at the ceiling.
\*
\* It models the allocator as one step: the lowest free slot below the ceiling
\* is taken. `BitPool.tla` proves that the two-level scan finds that slot.
\*
\* What it does not model: the two-level bitmask, the tag of a value, and the
\* byte width of the generation column. A value is its slot here, so a value
\* that moves into the wrong slot is not visible. The proof also folds two
\* instants that nothing observes: the instant inside `insert` where the bit
\* is set and the cell is not written yet, and the instant inside `remove` where
\* the value has moved out and the bit is not yet cleared. Nothing reads the
\* pool between the two halves of either, so the model states one step.

\* The slots the pool addresses: two of them, so the chart stays under its
\* state budget.
SLOTS == 0..1

\* The slots the columns address, which is the length of the payload column. The
\* drain walks this number, not the count.
CAPACITY == Cardinality(SLOTS)

\* The ceiling of the pool, which is the width of the handle's index field, or a
\* narrower limit that a caller states. A config sets it below the slot space, to
\* show the pool stop while a slot is still free.
CONSTANTS LIMIT

ASSUME LIMIT \in 1..CAPACITY

\* The top of the generation field, which no live slot carries. The model also
\* uses it as the generation of "the caller holds no handle for this slot".
RESERVED == 3

\* The generations a live slot carries.
GENERATIONS == 0..2

VARIABLES occ, init, gen, handed, len, refused, draining, yielded, cursor

vars == <<occ, init, gen, handed, len, refused, draining, yielded, cursor>>

\* occ: the slots whose occupancy bit is set, which is the bit column.
\* init: the slots whose cell holds a live value, which is the payload column.
\* gen: the generation of each slot, live even where the slot is a hole.
\* handed: the generation of the handle the caller holds for each slot, or
\*   RESERVED where the caller holds none.
\* len: the count the pool reports, which is `slots.len()`.
\* refused: the last insert was refused at the ceiling. It is an observable
\* flag only: the refusal leaves every other variable unchanged and is not
\* terminal, so any working step clears it.
\* draining: a `Drain` exists and holds the pool.
\* yielded: the pairs the drain has given the caller.
\* cursor: the next index the drain looks at.

\* The slots the pool may still mint: below the ceiling and with no bit.
Free == {k \in SLOTS : k < LIMIT} \ occ

\* The generation a slot carries after it is freed: one on, wrapping past the
\* value the handle's own generation field reserves.
NextGen(g) == IF g + 1 = RESERVED THEN 0 ELSE g + 1

Init ==
  /\ occ = {}
  /\ init = {}
  /\ gen = [k \in SLOTS |-> 0]
  /\ handed = [k \in SLOTS |-> RESERVED]
  /\ len = 0
  /\ refused = FALSE
  /\ draining = FALSE
  /\ yielded = {}
  /\ cursor = 0

\* `insert`: the bit pool takes the lowest free slot, the columns grow to
\* the capacity, the payload entry is written, and the handle is minted from
\* the generation the slot carries.
AnInsertTakesTheLowestFreeSlot ==
  /\ ~draining
  /\ \E k \in Free :
       /\ \A j \in Free : k <= j
       /\ occ' = occ \union {k}
       /\ init' = init \union {k}
       /\ handed' = [handed EXCEPT ![k] = gen[k]]
  /\ len' = len + 1
  /\ UNCHANGED <<gen, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}
  /\ cursor' = 0

\* `insert` with every slot under the ceiling taken. The bit pool returns None,
\* so the pool hands the value back as Err and changes nothing: no slot, no
\* generation bump, no payload write, length and handed-out handles unchanged.
\* Only the refusal flag moves, and a later operation still works.
AnInsertRefusesPastTheCeiling ==
  /\ ~draining
  /\ Free = {}
  /\ refused' = TRUE
  /\ UNCHANGED <<occ, init, gen, handed, len, draining>>
  /\ yielded' = {}
  /\ cursor' = 0

\* `remove`: `live_index` finds the slot, the value moves out, the bit is
\* freed, and the generation is bumped. The model states the three as one step,
\* because nothing observes the pool between them.
AValueIsTakenOutAndTheSlotIsHollowed ==
  /\ ~draining
  /\ \E k \in occ :
       /\ gen[k] = handed[k]
       /\ occ' = occ \ {k}
       /\ init' = init \ {k}
       /\ gen' = [gen EXCEPT ![k] = NextGen(@)]
  /\ len' = len - 1
  /\ UNCHANGED <<handed, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}
  /\ cursor' = 0

\* `replace`: the slot keeps its bit and its generation, and the caller gets
\* the value it displaced. A value is its slot here, so the pool is unchanged.
AValueIsReplacedInPlace ==
  /\ ~draining
  /\ \E k \in occ : gen[k] = handed[k]
  /\ UNCHANGED <<occ, init, gen, handed, len, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}
  /\ cursor' = 0

\* `clear`: the bit pool reports the occupied slots, so only those cells are
\* dropped and only those generations are bumped. A hole keeps its generation.
ThePoolIsCleared ==
  /\ ~draining
  /\ occ' = {}
  /\ init' = {}
  /\ gen' = [k \in SLOTS |-> IF k \in occ THEN NextGen(gen[k]) ELSE gen[k]]
  /\ len' = 0
  /\ UNCHANGED <<handed, draining>>
  /\ refused' = FALSE
  /\ yielded' = {}
  /\ cursor' = 0

\* `drain`: the caller takes the pool, and the walk starts at index 0.
YouAskForADrain ==
  /\ ~draining
  /\ draining' = TRUE
  /\ cursor' = 0
  /\ yielded' = {}
  /\ UNCHANGED <<occ, init, gen, handed, len>>
  /\ refused' = FALSE

\* `Drain::next` on a hole: the walk moves on and answers nothing.
TheDrainSkipsAHole ==
  /\ draining
  /\ cursor < CAPACITY
  /\ cursor \notin occ
  /\ cursor' = cursor + 1
  /\ UNCHANGED <<occ, init, gen, handed, len, refused, draining, yielded>>

\* `Drain::next` on an occupied slot: the handle is minted from the generation
\* the slot carries, the value moves out, the bit is freed, and the generation is
\* bumped.
TheDrainYieldsTheNextValue ==
  /\ draining
  /\ cursor < CAPACITY
  /\ cursor \in occ
  /\ gen[cursor] = handed[cursor]
  /\ occ' = occ \ {cursor}
  /\ init' = init \ {cursor}
  /\ gen' = [gen EXCEPT ![cursor] = NextGen(@)]
  /\ yielded' = yielded \union {<<cursor, gen[cursor]>>}
  /\ len' = len - 1
  /\ cursor' = cursor + 1
  /\ UNCHANGED <<handed, refused, draining>>

\* `Drain::next` past the last slot: the walk ends and answers nothing.
\* Every slot is a hole by then, and each one was yielded or was already a hole.
TheDrainStops ==
  /\ draining
  /\ cursor = CAPACITY
  /\ draining' = FALSE
  /\ UNCHANGED <<occ, init, gen, handed, len, refused, yielded, cursor>>

\* `Drop for Drain`: the rest of the walk runs at once, so the values the caller
\* did not take are dropped and every slot is freed and staled all the same.
TheDrainIsDropped ==
  /\ draining
  /\ occ' = {}
  /\ init' = {}
  /\ gen' = [k \in SLOTS |-> IF k \in occ THEN NextGen(gen[k]) ELSE gen[k]]
  /\ yielded' = yielded \union {<<k, gen[k]>> : k \in occ}
  /\ len' = 0
  /\ cursor' = CAPACITY
  /\ draining' = FALSE
  /\ UNCHANGED <<handed>>
  /\ refused' = FALSE

Next == AnInsertTakesTheLowestFreeSlot \/ AnInsertRefusesPastTheCeiling
        \/ AValueIsTakenOutAndTheSlotIsHollowed \/ AValueIsReplacedInPlace
        \/ ThePoolIsCleared \/ YouAskForADrain
        \/ TheDrainSkipsAHole \/ TheDrainYieldsTheNextValue
        \/ TheDrainStops \/ TheDrainIsDropped

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ occ \subseteq SLOTS
  /\ init \subseteq SLOTS
  /\ gen \in [SLOTS -> GENERATIONS]
  /\ handed \in [SLOTS -> GENERATIONS \union {RESERVED}]
  /\ len \in 0..LIMIT
  /\ refused \in BOOLEAN
  /\ draining \in BOOLEAN
  /\ yielded \subseteq SLOTS \X GENERATIONS
  /\ cursor \in 0..CAPACITY

\* The bit is set exactly where a value is live. This is the claim that every
\* `assume_init_ref`, `assume_init_mut`, `assume_init_read` and `assume_init_drop`
\* of the module rests on. `init` exists as its own column only so that the
\* claim can fail.
TheBitIsSetExactlyWhereAValueIsLive ==
  occ = init

\* Every occupied slot is counted once, so `len` is a read and not a popcount.
TheCountIsTheOccupiedSlots ==
  len = Cardinality(occ)

\* The handle the caller holds for an occupied slot carries the generation that
\* slot carries, so the handle resolves to its own value.
ALiveHandleNamesItsSlot ==
  \A k \in occ : handed[k] = gen[k]

\* A slot with no bit holds no value, so a read of it has nothing to read.
AHoleNamesNothing ==
  \A k \in SLOTS : k \notin occ => k \notin init

\* A hole carries a generation the caller's handle does not name, so a freed
\* handle resolves to nothing. A missing bump in `remove`, in `clear` or in
\* the drain breaks this.
AStaleHandleNamesNothing ==
  \A k \in SLOTS : k \notin occ => gen[k] # handed[k]

\* No slot is taken while a lower slot was never minted, so the pool fills from
\* the bottom. `BitPool.tla` proves that the scan finds the lowest free slot;
\* this rule checks that the sparse pool takes what the scan reports.
TheLowestFreeSlotIsTaken ==
  \A k \in occ : \A j \in SLOTS : j < k => handed[j] # RESERVED

\* No slot past the ceiling is ever minted, so a handle never truncates an index
\* away and a payload sized off the ceiling stays reachable.
NoSlotPastTheCeilingIsMinted ==
  \A k \in SLOTS : handed[k] # RESERVED => k < LIMIT

\* An insert refused only while no slot under the ceiling was free, and the
\* refusal left every column as it was.
TheRefusalOnlyHappensAtTheCeiling ==
  refused => Free = {}

\* The drain gives each occupied slot once, in ascending order, with the
\* generation that slot carried. Every slot below the cursor is a hole, so the
\* walk skipped nothing that held a value.
TheDrainYieldsEachOccupiedSlotOnce ==
  /\ Cardinality({p[1] : p \in yielded}) = Cardinality(yielded)
  /\ \A p \in yielded : p[1] < cursor
  /\ \A p \in yielded : p[1] \notin occ
  /\ \A p \in yielded : gen[p[1]] = NextGen(p[2])
  /\ \A k \in SLOTS : k < cursor => k \notin occ

\* The drain leaves the pool empty, and so does a drain that the caller drops
\* before it is finished: both walk to the last slot.
TheDrainEmptiesThePool ==
  /\ (draining = FALSE /\ cursor > 0) => occ = {}
  /\ (draining /\ cursor = CAPACITY) => occ = {}

====
