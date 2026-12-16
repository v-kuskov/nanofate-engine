---- MODULE HandleGeneration ----
EXTENDS Integers, FiniteSets

\* The handle of `crates/containers/src/lib.rs`, at widths small enough for TLC to
\* walk the whole generation cycle.
\*
\* A handle is two fields: a low index and a high generation. A Pool keeps one
\* generation per slot, and resolves a handle when the slot is occupied and its
\* stored generation equals the one the handle holds. Freeing a slot bumps the
\* generation, and the bump skips the all-ones value of the generation field, so
\* a live slot never carries the reserved value. The only handle that is all
\* ones is therefore the top index with the reserved generation, which is what
\* `Default` yields, and no live slot can match it.
\*
\* This proof shrinks the 12-bit generation field to GEN_BITS bits, which leaves
\* 0..RESERVED-1 usable and reserves RESERVED, so a slot comes round to a
\* generation it carried before after RESERVED frees. It shrinks the 20-bit
\* index field to INDEX_BITS bits, and grows the pool to that ceiling one slot
\* at a time rather than in steps of 4096. Every other line is the line of the
\* code: the reserved value derived from the declared width, the bump that skips
\* it, the occupancy test before the generation test, the truncation of the
\* index in `from_parts`, and the generation column that an insert reads and
\* that a removal and a clear bump.
\*
\* The wrap past the reserved value is accepted correct behavior: the code
\* documents that no use-case holds a handle through 4095 reuses of its slot,
\* so a slot coming round to an older generation is not a defect. Two configs
\* split the proof: HandleGeneration stops the free count under the cycle, so
\* AStaleHandleNamesNothing holds there; HandleGenerationWrap lets the free count
\* reach the cycle, where AStaleHandleResolvesOnlyAfterTheCycle states that a
\* stale handle resolves again only after the whole cycle.
\*
\* What it does not model: the payload, the scan that decides which free slot a
\* mint takes, the growth in steps of 4096 slots, and the refusal at the
\* ceiling (allocate returns None, not a panic, and changes nothing). The scan
\* and the refusal are the subject of `docs/tla/containers/bit-pool`.

CONSTANTS INDEX_BITS, GEN_BITS, FREE_BOUND

\* Slots the pool addresses at its ceiling, which is the width of the index
\* field: a pool never mints an index its handle would truncate away.
SLOTS == 2^INDEX_BITS

\* The all-ones value of the generation field, which no live slot carries.
RESERVED == 2^GEN_BITS - 1

\* Frees that bring a slot back to a generation it carried before: the usable
\* values 0..RESERVED-1, and then the bump skips RESERVED.
CYCLE == RESERVED

ASSUME INDEX_BITS \in 1..2
ASSUME GEN_BITS \in 2..3
ASSUME INDEX_BITS + GEN_BITS <= 32

VARIABLES capacity, occ, gen, frees

vars == <<capacity, occ, gen, frees>>

\* capacity: slots the pool addresses right now, which the bit pool grows.
\* occ: the slots that hold a value.
\* gen: the generation column, one entry per addressable slot.
\* frees: how many times each addressable slot has been freed.


\* Slots the pool addresses right now.
Slots == 0..(capacity - 1)

\* Indices a handle can carry.
IndexSpace == 0..(SLOTS - 1)

\* Generations a live slot can carry.
Generations == 0..(RESERVED - 1)

\* Every pair of index and generation a handle can hold, the reserved generation
\* included.
Pairs == {<<i, g>> : i \in IndexSpace, g \in 0..RESERVED}

\* The pairs a handle may legally hold, which is what `from_parts` is contracted to
\* receive.
LegalPairs == {<<i, g>> : i \in IndexSpace, g \in Generations}

Index(p) == p[1]
Gen(p) == p[2]

\* The u32 a pair packs into, as `from_parts` shifts it.
HandleValue(p) == Gen(p) * SLOTS + Index(p)

\* The all-ones value of the two declared fields. It is `u32::MAX` when the two
\* widths fill the u32, which the default declaration does.
AllOnes == SLOTS * 2^GEN_BITS - 1

\* The two fields a value splits into, as `index` and `generation` read them.
Split(v) == <<v % SLOTS, v \div SLOTS>>

\* The generation a freed slot carries next: one on, except that the last usable
\* value goes to zero, so the reserved value is skipped.
Bump(g) == IF g + 1 = RESERVED THEN 0 ELSE g + 1

RECURSIVE BumpedTimes(_)
BumpedTimes(n) == IF n = 0 THEN 0 ELSE Bump(BumpedTimes(n - 1))

\* Whether the occupancy column reports the slot as occupied. An index the
\* column does not address is not occupied, which is what makes a handle past
\* the addressable end name nothing.
IsUsed(i) == i \in Slots /\ i \in occ

\* The slot a handle names, if it names a live one: the occupancy test first, the
\* generation test second. The first test is what keeps the second read inside the
\* column.
Resolves(p) ==
  IF IsUsed(Index(p)) THEN gen[Index(p)] = Gen(p) ELSE FALSE

\* The pairs the pool stands behind right now: one per occupied slot.
LivePairs == {<<s, gen[s]>> : s \in occ}

\* The pairs the pool handed out and has since freed. A slot lives at free count
\* k with generation k % RESERVED, so the pairs of the lives that ended follow
\* from the free count.
Stale == UNION {{<<s, k % RESERVED>> : k \in 0..(frees[s] - 1)} : s \in Slots}


\* A pool that addresses no slot, with an empty generation column.
Init ==
  /\ capacity = 0
  /\ occ = {}
  /\ gen = [s \in 0..-1 |-> 0]
  /\ frees = [s \in 0..-1 |-> 0]

\* An insert finds a free slot, marks it occupied and mints the pair that slot
\* already carries. The code takes the lowest free slot; this model takes any.
ASlotIsMinted ==
  /\ \E s \in {i \in Slots : i \notin occ} :
       /\ occ' = occ \union {s}
       /\ UNCHANGED <<capacity, gen, frees>>

\* An insert finds no free slot, so the pool addresses one more slot and the
\* insert takes it. The code adds a step of 4096 slots; this model adds one.
ASlotIsTakenInANewSlot ==
  /\ capacity < SLOTS
  /\ {i \in Slots : i \notin occ} = {}
  /\ capacity' = capacity + 1
  /\ occ' = occ \union {capacity}
  /\ gen' = [s \in 0..capacity |-> IF s = capacity THEN 0 ELSE gen[s]]
  /\ frees' = [s \in 0..capacity |-> IF s = capacity THEN 0 ELSE frees[s]]

\* A removal, or one step of a drain, takes one value out: the slot is freed and
\* its generation goes one on, past the reserved value.
ASlotIsFreed ==
  /\ \E s \in occ :
       /\ occ' = occ \ {s}
       /\ gen' = [gen EXCEPT ![s] = Bump(gen[s])]
       /\ frees' = [frees EXCEPT ![s] = frees[s] + 1]
       /\ UNCHANGED capacity

\* A clear frees every live slot and bumps each of their generations, and leaves
\* the slots that were already free alone.
ThePoolIsCleared ==
  /\ occ # {}
  /\ occ' = {}
  /\ gen' = [s \in Slots |-> IF s \in occ THEN Bump(gen[s]) ELSE gen[s]]
  /\ frees' = [s \in Slots |-> IF s \in occ THEN frees[s] + 1 ELSE frees[s]]
  /\ UNCHANGED capacity

Next == ASlotIsMinted \/ ASlotIsTakenInANewSlot \/ ASlotIsFreed
        \/ ThePoolIsCleared

Spec == Init /\ [][Next]_vars


TypeOK ==
  /\ occ \subseteq Slots
  /\ DOMAIN gen = Slots
  /\ DOMAIN frees = Slots
  /\ \A s \in Slots : gen[s] \in Generations
  /\ \A s \in Slots : frees[s] \in Nat

\* A live slot never carries the reserved value, so the generation an insert
\* mints with is always a usable one. This is the fact the whole crate rests on.
TheReservedGenerationIsNeverLive ==
  \A s \in occ : gen[s] # RESERVED

\* The generation column follows the bump: one on per free, and the last usable
\* value goes to zero. The reserved value is skipped, never stored and never
\* wrapped to.
TheBumpSkipsTheReservedGeneration ==
  \A s \in Slots :
    /\ gen[s] = BumpedTimes(frees[s])
    /\ gen[s] = frees[s] % RESERVED

\* No pair the pool stands behind is the all-ones value. The top index is
\* mintable, so the generation field alone keeps the pair out of it.
NoMintedHandleIsInvalid ==
  \A p \in LivePairs : HandleValue(p) # AllOnes

\* A pair the pool handed out before and has since freed names nothing, while
\* the slot has not been freed the full cycle. This rule holds in the config
\* that stops the free count under the cycle; the wrap config does not check
\* it, because the wrap is accepted behavior and stated by the next rule.
AStaleHandleNamesNothing ==
  \A p \in Stale : ~Resolves(p)

\* The one way a stale pair names something again is the wrap: the slot must have
\* been freed the whole cycle, so the generation column has come round to a value
\* it carried before.
AStaleHandleResolvesOnlyAfterTheCycle ==
  \A p \in Stale : Resolves(p) => frees[Index(p)] >= CYCLE

\* A handle whose index the slot column does not address names nothing, which is
\* what makes the reserved handle's index harmless.
AnIndexOutsideTheSlotSpaceNamesNothing ==
  \A p \in Pairs : Index(p) \notin Slots => ~Resolves(p)

\* A handle names a live value exactly when its index is occupied and the slot
\* carries the generation the handle holds. Nothing else makes a handle live, so
\* two handles with one index name a live value only when their generations
\* agree.
TheGenerationGatesLiveness ==
  /\ \A p \in Pairs : Resolves(p) <=> p \in LivePairs
  /\ \A p, q \in Pairs :
       Index(p) = Index(q) /\ Resolves(p) /\ Resolves(q) => Gen(p) = Gen(q)

\* A legal pair packs into a handle that splits back into the same pair, because
\* the two fields do not overlap for widths that fit the u32.
ThePairRoundTrips ==
  \A p \in LegalPairs : Split(HandleValue(p)) = p

\* The handle `Default` yields is the all-ones value: the top index with the
\* reserved generation. It names nothing.
TheDefaultHandleNamesNothing ==
  ~Resolves(<<SLOTS - 1, RESERVED>>)

\* The pool grows to the field its handle declares and stops there, so it never
\* mints an index the handle would truncate into a narrower one.
ThePoolNeverGrowsPastTheIndexField ==
  capacity \in 0..SLOTS

\* The bound on the free count of one slot. It is what decides whether the wrap is
\* in the model, so each config sets it.
TheFreeCountStaysUnderTheBound ==
  \A s \in Slots : frees[s] <= FREE_BOUND

====
