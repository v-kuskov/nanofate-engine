---- MODULE BitPool ----
EXTENDS Integers, FiniteSets, Sequences

\* The free-slot allocator of `crates/containers/src/bit_pool.rs`, at a word
\* width small enough for TLC to walk every state.
\*
\* Level 0 holds one bit per slot, set where the slot is occupied. Level 1 holds
\* one bit per level-0 word, set where that word has no free slot. The lowest
\* free slot is then two trailing-zero counts: one on the inverted level-1 word,
\* one on the inverted level-0 word.
\*
\* This proof shrinks the 64-bit word to a word of BITS bits, so one growth step
\* is BITS*BITS slots. Every other line is the line of the code: two levels, the
\* scan that skips a full level-1 word, the level-1 bit that is set only when its
\* word turns full, the level-1 bit that is cleared without a test on release,
\* the growth that appends one level-1 word and BITS level-0 words, and the
\* refusal past the caller's ceiling. \`allocate\` reports None instead of
\* panicking: it finds the lowest free slot, grows one step when no slot is free
\* and capacity is under the ceiling, and otherwise returns None without touching
\* occupancy or marking a slot used. A refusal is a step that changes nothing
\* but the observable refusal flag; the pool stays usable and the next free,
\* clear or allocate still works. The flag records the last operation, so a
\* working step clears it. One step of the code is folded: \`allocate\` grows and
\* then scans again, and this proof does both in one step, because nothing
\* observes the pool between them.
\*
\* What it does not model: the payload, the generation column, and the handle
\* that keys them. Those belong to the containers that use the pool. It also
\* does not model the constructor \`with_limit\` returning None when the limit
\* is wider than the index field: LIMIT is a valid constant here. It does not
\* model a release of a slot that is not occupied: the code states that as a
\* debug assertion, and a caller that breaks it has already lost. Generation
\* wrap is outside this module; \`HandleGeneration\` documents it.

CONSTANTS BITS, LIMIT

\* Slots one growth step adds.
STEP == BITS * BITS

\* A word with every bit set: what the code spells `u64::MAX`.
FULL == 0..(BITS - 1)

ASSUME BITS \in {2, 3}
ASSUME LIMIT > 0

VARIABLES occ, blk, used, handed, refused

vars == <<occ, blk, used, handed, refused>>

\* Level 0: one bit per slot, set where the slot is occupied.
\* Level 1: one bit per level-0 word, set where that word is full.
\* used: occupied slots.
\* handed: every index the pool ever handed out.
\* refused: the last operation was a refusal at the ceiling. It is not
\* terminal: every working step clears it and the pool state is unchanged.


\* The level-0 word that holds slot `i`, as a position in `occ`.
WordOf(i) == i \div BITS + 1

\* The bit that holds slot `i` in its word.
BitOf(i) == i % BITS

\* Slots the pool addresses right now.
Slots == 0..(Len(occ) * BITS - 1)

\* Slots the pool addresses right now, which is `blocks.len() * 4096`.
Capacity == Len(occ) * BITS

IsFree(i) == BitOf(i) \notin occ[WordOf(i)]

FreeSlots == {i \in Slots : IsFree(i)}

\* The answer the code must give: the lowest free slot, or -1 for a full pool.
LowestFree ==
  IF FreeSlots = {} THEN -1
  ELSE CHOOSE i \in FreeSlots : \A j \in FreeSlots : i <= j


\* `lowest_free`, transcribed: skip a full level-1 word, take the lowest clear
\* bit of the first level-1 word with room, then the lowest clear bit of the
\* level-0 word under it. A level-1 word that claims room under a full word
\* names no slot rather than inventing one, which is the release path of the code.

RECURSIVE ScanFrom(_, _, _)
ScanFrom(o, b, k) ==
  IF k > Len(b) THEN -1
  ELSE IF b[k] = FULL THEN ScanFrom(o, b, k + 1)
  ELSE LET clear == FULL \ b[k]
           bit == CHOOSE x \in clear : \A y \in clear : x <= y
           w == (k - 1) * BITS + bit + 1
           free == FULL \ o[w]
       IN  IF free = {} THEN -1
           ELSE (w - 1) * BITS + (CHOOSE x \in free : \A y \in free : x <= y)

Scan == ScanFrom(occ, blk, 1)


Init ==
  /\ occ = <<>>
  /\ blk = <<>>
  /\ used = 0
  /\ handed = {}
  /\ refused = FALSE

\* An ask that finds a free slot under the ceiling takes it, and keeps the
\* level-1 word above it in step.
AllocateTheLowestFreeSlot ==
  /\ Scan # -1
  /\ Scan < LIMIT
  /\ LET i == Scan
         w == WordOf(i)
         word == occ[w] \union {BitOf(i)}
         bw == WordOf(w - 1)
     IN  /\ occ' = [occ EXCEPT ![w] = word]
         /\ blk' = [blk EXCEPT ![bw] =
                       IF word = FULL THEN @ \union {BitOf(w - 1)} ELSE @]
  /\ used' = used + 1
  /\ handed' = handed \union {Scan}
  /\ refused' = FALSE

\* An ask that finds no free slot adds one step, then takes the first slot of
\* it. `grow` appends one level-1 word and the BITS level-0 words under it.
AllocateByAddingAStep ==
  /\ Scan = -1
  /\ Capacity < LIMIT
  /\ occ' = Append(occ, {0}) \o [k \in 1..(BITS - 1) |-> {}]
  /\ blk' = Append(blk, {})
  /\ used' = used + 1
  /\ handed' = handed \union {Capacity}
  /\ refused' = FALSE

\* No step fits under the ceiling, or a slot the scan found is past the
\* ceiling the keying handle can name. The code returns None and changes
\* nothing: occupancy, block bits, count and handed-out indices all stay.
\* Refusal is idempotent and non-terminal; a later working step clears the
\* observable refusal flag.
ThePoolRefusesPastTheCeiling ==
  /\ \/ Scan = -1 /\ Capacity >= LIMIT
     \/ Scan # -1 /\ Scan >= LIMIT
  /\ refused' = TRUE
  /\ UNCHANGED <<occ, blk, used, handed>>

\* A slot is freed. The bit that just emptied leaves its word not full, so the
\* level-1 bit is cleared without a test, one write fewer.
ASlotIsFreed ==
  /\ \E i \in {j \in Slots : BitOf(j) \in occ[WordOf(j)]} :
       LET w == WordOf(i)
           word == occ[w] \ {BitOf(i)}
           bw == WordOf(w - 1)
       IN  /\ occ' = [occ EXCEPT ![w] = word]
           /\ blk' = [blk EXCEPT ![bw] = @ \ {BitOf(w - 1)}]
  /\ used' = used - 1
  /\ handed' = handed
  /\ refused' = FALSE

\* Every slot is freed at once and the steps already grown stay.
ThePoolIsCleared ==
  /\ occ' = [k \in 1..Len(occ) |-> {}]
  /\ blk' = [k \in 1..Len(blk) |-> {}]
  /\ used' = 0
  /\ handed' = handed
  /\ refused' = FALSE

Next == AllocateTheLowestFreeSlot \/ AllocateByAddingAStep
        \/ ThePoolRefusesPastTheCeiling \/ ASlotIsFreed
        \/ ThePoolIsCleared

Spec == Init /\ [][Next]_vars


TypeOK ==
  /\ used \in 0..LIMIT
  /\ refused \in BOOLEAN
  /\ Len(occ) = Len(blk) * BITS
  /\ \A k \in 1..Len(occ) : occ[k] \subseteq FULL
  /\ \A k \in 1..Len(blk) : blk[k] \subseteq FULL

\* Every occupied slot is counted once, so `len` is a read and not a popcount.
TheCountIsTheOccupiedSlots ==
  used = Cardinality({i \in Slots : BitOf(i) \in occ[WordOf(i)]})

\* A level-1 bit is set exactly where its level-0 word is full. A bit left set
\* over a word with room hides that word from the scan, and the slot is lost
\* until the pool is cleared; a bit left clear over a full word costs one read.
TheBlockBitFollowsItsWord ==
  \A w \in 1..Len(occ) :
    (BitOf(w - 1) \in blk[WordOf(w - 1)]) <=> occ[w] = FULL

\* A refusal happened only while no slot under the ceiling was free: either
\* the pool is full, or the lowest free slot is past the ceiling. A working
\* step clears the flag, so the state stays usable.
TheRefusalOnlyHappensAtTheCeiling ==
  refused =>
    (Scan = -1 /\ Capacity >= LIMIT) \/ (Scan # -1 /\ Scan >= LIMIT)

\* The two trailing-zero counts find the lowest free slot, or report that every
\* addressable slot is taken.
TheScanFindsTheLowestFreeSlot ==
  Scan = LowestFree

\* The scan never names a slot that is taken.
TheScanNamesOnlyFreeSlots ==
  Scan = -1 \/ Scan \in FreeSlots

\* No index past the caller's ceiling is ever handed out, so a handle never
\* truncates an index away and a payload sized off the ceiling stays reachable.
NoIndexPastTheCeilingIsHandedOut ==
  handed \subseteq 0..(LIMIT - 1)

\* Growth is in whole steps: one level-1 word per step, BITS level-0 words under
\* it, so the level count stays at two however many steps there are.
ThePoolGrowsInWholeSteps ==
  Len(occ) = Len(blk) * BITS

\* A step is added only while one fits under the ceiling, so the pool reaches at
\* most one step past the ceiling and never more.
ThePoolGrowsOneStepPastTheCeilingAtMost ==
  Capacity <= LIMIT - 1 + STEP

====
