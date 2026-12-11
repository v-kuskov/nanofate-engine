---- MODULE BundleLayout ----
EXTENDS Naturals, FiniteSets

\* The layout of one Bundle: one entry per Asset Id, one Member per name.
\*
\* The parts of a Bundle arrive from parallel tasks: the root first, then every
\* Member that a processor requested, in whatever order the drain reaches them.
\* The layout is built once, at the end, and the writer takes it. The design
\* puts the rule in that constructor, so the writer cannot refuse anything: it
\* writes what the layout accepted.
\*
\* The interesting case is a name that a root and a Member share. A check that
\* compares the Members with each other passes it, and the name table then
\* holds two rows for one name, so a reader that asks for that name reaches one
\* of two payloads and nothing says which.
\*
\* Constants, so the configs tell the cases apart:
\*   RootAndMemberCollide   a Member carries the name of the root.
\*   MemberAndMemberCollide two Members carry one name.
\*   Checks                 "all" is the design; "members-only" is the defect.
\*
\* A config that holds a collision under "all" is a positive case: the design
\* refuses the layout, so every invariant holds and nothing is refuted. The
\* members-only config is the one refutation: the same root-versus-Member
\* collision passes a check that compares only the Members, and one name then
\* reaches two parts.
\*
\* What this proof leaves out:
\*
\*   The request map and the drain that produce the parts. BundleCook proves
\*   that the drain terminates and that the table is the closure of the roots;
\*   this proof starts where that one ends, with the set of parts in hand.
\*
\*   The Asset Id half of the constructor. The file holds one entry per Asset Id
\*   as well as one entry per name, and the constructor refuses two parts of one
\*   id, but no invariant here reads an id, so this proof states the name half
\*   alone.
\*
\*   The unnamed parts. Every part in this model carries a name, and name_count
\*   counts only the parts that carry one, so a part without a name is
\*   abstracted away: it holds no row of the name table and meets no collision.
\*   The writer records one entry for every part, named or not, which
\*   EveryPartIsAnEntry states for the parts of this model.
\*
\*   The text of a name, which the constructor refuses too: a name that holds a
\*   character that is not ASCII, and a name of more than 1024 characters. Each
\*   rule constrains one name on its own and says nothing about the relation
\*   between two parts, which is what every invariant here states. The tests pin
\*   both rules, a_layout_refuses_a_name_that_is_not_ascii and
\*   a_layout_refuses_a_name_longer_than_the_limit in
\*   crates/assets/tests/file.rs. The same tests pin the rule that the name table
\*   starts on a 4096 byte boundary,
\*   the_format_constants_match_the_file_that_the_writer_produces. This model
\*   holds no offset and abstracts the file to none, old and new, so it states
\*   none of the three rules.

CONSTANTS RootAndMemberCollide, MemberAndMemberCollide, Checks

ASSUME RootAndMemberCollide \in BOOLEAN
ASSUME MemberAndMemberCollide \in BOOLEAN
ASSUME Checks \in {"all", "members-only"}

Parts == {1, 2, 3}
Members == {2, 3}
Names == {"hero", "body", "tail"}

\* The name that each part carries: the root, then the two Members.
PartName == [i \in Parts |->
              IF i = 1 THEN "hero"
              ELSE IF i = 2 THEN (IF RootAndMemberCollide THEN "hero" ELSE "body")
              ELSE (IF MemberAndMemberCollide THEN "body" ELSE "tail")]

AnyCollision == \E i, j \in Parts : i # j /\ PartName[i] = PartName[j]
MemberCollision == \E i, j \in Members : i # j /\ PartName[i] = PartName[j]

\* The collision policy in force. Under "all" the constructor refuses any two
\* parts that carry one name, and under "members-only" it compares the Members
\* with each other alone. This is the collision half of what the constructor
\* refuses and no more: the constructor also refuses two parts of one Asset Id,
\* a name that is not ASCII, and a name longer than 1024 characters, which this
\* model leaves out.
Refuses == IF Checks = "all" THEN AnyCollision ELSE MemberCollision

\* The rows of the name table that an accepted layout holds.
Rows == [n \in Names |-> Cardinality({i \in Parts : PartName[i] = n})]

VARIABLES phase, packed, entries, rows, file

vars == <<phase, packed, entries, rows, file>>

TypeOK ==
  /\ phase \in {"start", "packing", "refused", "written"}
  /\ packed \subseteq Members
  /\ entries \subseteq Parts
  /\ rows \in [Names -> Nat]
  /\ file \in {"none", "old", "new"}

Init ==
  /\ phase = "start"
  /\ packed = {}
  /\ entries = {}
  /\ rows = [n \in Names |-> 0]
  /\ file \in {"none", "old"}

AnAssetIsPacked ==
  /\ phase \in {"start", "packing"}
  /\ \E i \in Members \ packed : packed' = packed \cup {i}
  /\ phase' = "packing"
  /\ UNCHANGED <<entries, rows, file>>

\* The one constructor decides. A refusal leaves the file that the last cook
\* wrote; an accepted layout is what the writer writes.
TheLayoutIsBuilt ==
  /\ phase = "packing"
  /\ packed = Members
  /\ IF Refuses
       THEN phase' = "refused"
            /\ UNCHANGED <<packed, entries, rows, file>>
       ELSE phase' = "written"
            /\ entries' = Parts
            /\ rows' = Rows
            /\ file' = "new"
            /\ UNCHANGED <<packed>>

Done ==
  /\ phase \in {"refused", "written"}
  /\ UNCHANGED vars

Next == AnAssetIsPacked \/ TheLayoutIsBuilt \/ Done

Spec == Init /\ [][Next]_vars

\* One name reaches one Member.
OneMemberPerName == \A n \in Names : rows[n] <= 1

\* The file holds every part that the layout accepted.
EveryPartIsAnEntry == phase = "written" => entries = Parts

\* A name that two parts share is refused, whichever two parts they are. A
\* config that holds no collision leaves this rule true in every state, so only
\* a config with a collision checks it.
ANameCollisionIsReported ==
  (RootAndMemberCollide \/ MemberAndMemberCollide) => phase # "written"

\* The writer takes an accepted layout and cannot refuse it.
TheWriterCannotFail == phase = "written" => file = "new"

\* A refusal writes nothing, so it leaves no new file: the file that the last
\* cook wrote stays as it was. A config that reaches no refusal leaves this rule
\* true in every state, so only a config with a collision checks it.
ARefusedLayoutWritesNothing == phase = "refused" => file # "new"

\* No part is lost between the drain and the file.
NoPartIsLost == phase = "written" => packed \subseteq entries

====
