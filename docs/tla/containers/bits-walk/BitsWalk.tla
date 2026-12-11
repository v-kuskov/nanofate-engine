---- MODULE BitsWalk ----
EXTENDS Integers, FiniteSets, Sequences

\* The occupancy walk of `crates/containers/src/bits.rs`, at a word width small enough
\* for TLC to walk every state.
\*
\* An occupancy column is a run of words, one bit per slot. `is_set` answers
\* whether one slot is taken, and `Indices` reports every taken slot, ascending.
\* Four containers read the column through these two: the sparse pool and the
\* sparse map walk it, and the sparse map and the bit pool ask it. A defect here
\* is a defect in four places.
\*
\* This proof shrinks the 64-bit word to a word of W bits, and the column to NW
\* words, so the walk covers NW*W slots. Every other line is the line of the
\* code: the copy of the current word, the lowest bit of that copy, the clear of
\* that bit, the base index taken from the word's place in the slice, the load
\* of the next word when the copy is empty, and the end when no word is left.
\* The code takes a word even when that word is empty and then loops again, and
\* the model has a step of its own for it, so the chart can name it.
\*
\* What it does not model: the payload, the generation column, and the handle
\* that keys them. It also does not model the borrow the iterator holds: the
\* walk reads the column and never writes it, so the model keeps the column as
\* the caller handed it over. It does not model a clear of a zero copy either:
\* the code tests the copy before it subtracts, so no caller reaches it.

CONSTANTS W, NW

\* Every column the caller can hand over: NW words of W bits.
Words == [1..NW -> SUBSET (0..(W - 1))]

ASSUME W \in {2, 3}
ASSUME NW \in {1, 2, 3}

VARIABLES given, words, cursor, bits, base, yielded, steps, done

vars == <<given, words, cursor, bits, base, yielded, steps, done>>

\* The slots the column addresses.
Slots == 0..(Len(words) * W - 1)

\* given: the column the caller handed over, which the walk only reads.
\* words: the column the walk borrows.
\* cursor: the words the walk has taken from the slice.
\* bits: the copy of the current word, with the reported bits cleared.
\* base: the index the low bit of the copy stands for.
\* yielded: the indices the walk has reported, ascending.
\* steps: the steps the walk has taken.
\* done: the walk has ended.


\* `is_set`, transcribed: the word the index lands in, then the bit of that
\* word. An index past the words lands in no word, and the code answers false.
IsSet(i) ==
  LET w == i \div W
      b == i % W
  IN  IF w < Len(words) THEN b \in words[w + 1] ELSE FALSE

\* The indices whose bit is set.
SetBits == {i \in Slots : IsSet(i)}

\* The indices the walk has reported.
Reported == {yielded[k] : k \in 1..Len(yielded)}

\* The lowest bit of a word, which is what `trailing_zeros` finds.
LowestBit(S) == CHOOSE x \in S : \A y \in S : x <= y


Init ==
  /\ \E w \in Words :
       /\ given = w
       /\ words = w
  /\ cursor = 0
  /\ bits = {}
  /\ base = 0
  /\ yielded = <<>>
  /\ steps = 0
  /\ done = FALSE

\* `next`, transcribed: the copy holds a bit, so report the lowest one and
\* clear it. `bits &= bits - 1` clears the lowest set bit, which is set
\* subtraction.
TheWalkReportsTheLowestSetBit ==
  /\ ~done
  /\ bits # {}
  /\ LET b == LowestBit(bits)
     IN  /\ yielded' = Append(yielded, base + b)
         /\ bits' = bits \ {b}
  /\ steps' = steps + 1
  /\ UNCHANGED <<given, words, cursor, base, done>>

\* `next`, transcribed: the copy is empty, so take the next word and its base.
\* The base is the word's place in the slice times the word width, and the place
\* is what `enumerate` hands over. The word is taken whether or not it holds a
\* bit, so this step is the one that skips an empty word.
TheWalkTakesTheNextWord ==
  /\ ~done
  /\ bits = {}
  /\ cursor < Len(words)
  /\ bits' = words[cursor + 1]
  /\ base' = cursor * W
  /\ cursor' = cursor + 1
  /\ steps' = steps + 1
  /\ UNCHANGED <<given, words, yielded, done>>

\* `next`, transcribed: the copy is empty and no word is left, so the walk
\* ends. `self.words.next()?` is the whole of this step.
TheWalkEnds ==
  /\ ~done
  /\ bits = {}
  /\ cursor = Len(words)
  /\ done' = TRUE
  /\ steps' = steps + 1
  /\ UNCHANGED <<given, words, cursor, bits, base, yielded>>

\* The code has no such step. An ended walk is a terminal state of the model, and
\* this step keeps the deadlock rule quiet about it.
Done == done /\ UNCHANGED vars

Next == TheWalkReportsTheLowestSetBit \/ TheWalkTakesTheNextWord
        \/ TheWalkEnds \/ Done

Spec == Init /\ [][Next]_vars


TypeOK ==
  /\ given \in Words
  /\ words \in Words
  /\ cursor \in 0..Len(words)
  /\ bits \subseteq 0..(W - 1)
  /\ base \in 0..(Len(words) * W)
  /\ \A k \in 1..Len(yielded) : yielded[k] \in Slots
  /\ steps \in Nat
  /\ done \in BOOLEAN

\* Every index the walk reports is set in the column, so every `assume_init_ref`
\* in the crate reads an entry that `insert` wrote.
TheWalkReportsOnlySetBits ==
  \A k \in 1..Len(yielded) : IsSet(yielded[k])

\* Each index the walk reports is greater than the one before it, so no two
\* `&mut` in the mutable iterators alias.
TheWalkIsStrictlyAscending ==
  \A k \in 1..(Len(yielded) - 1) : yielded[k] < yielded[k + 1]

\* The walk reports each set bit once: no index twice at any time, and the set
\* bits in full when the walk ends.
TheWalkReportsEachSetBitOnce ==
  /\ \A k \in 1..Len(yielded) : \A j \in 1..Len(yielded) : yielded[k] = yielded[j] => k = j
  /\ done => Reported = SetBits

\* The walk reports from a copy, so the column the caller handed over is the
\* column the walk reads, in every state of the walk.
TheWalkLeavesTheWordsAlone ==
  words = given

\* The walk ends only after it takes every word and empties its copy, and no set
\* bit is left when it ends.
TheWalkStopsAfterTheLastSetBit ==
  /\ done => bits = {}
  /\ done => cursor = Len(words)
  /\ done => \A i \in Slots : IsSet(i) => \E k \in 1..Len(yielded) : yielded[k] = i

\* `is_set` answers false for every index the words do not address. This is what
\* makes a handle past the addressable end name nothing, and it is what stops the
\* generation read behind the test in `live_index`.
AnIndexPastTheWordsIsNotSet ==
  \A i \in (Len(words) * W)..(Len(words) * W + W - 1) : ~IsSet(i)

\* The test on an index is the test on the bit of the word that holds it, and the
\* base plus a bit of the copy reproduces the index. The base is the word's place
\* in the slice times the width, so a base taken from the word's value or from
\* its place plus one would name the wrong slots.
TheWordAndBitSplit ==
  /\ \A k \in 1..Len(words) : \A b \in 0..(W - 1) :
       IsSet((k - 1) * W + b) <=> b \in words[k]
  /\ base % W = 0
  /\ cursor > 0 => base = (cursor - 1) * W
  /\ \A b \in bits : IsSet(base + b)

\* One step reports one set bit. One step takes one word, empty or not. One step
\* ends the walk. So the walk ends in `set bits + words + 1` steps, and it never
\* takes a word twice.
TheWalkTakesOneStepPerSetBit ==
  steps = Len(yielded) + cursor + (IF done THEN 1 ELSE 0)

====
