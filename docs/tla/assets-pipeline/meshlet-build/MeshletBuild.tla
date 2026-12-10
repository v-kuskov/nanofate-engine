---- MODULE MeshletBuild ----
EXTENDS Naturals, FiniteSets

\* The meshlet packing of one detail level of one mesh.
\*
\* meshoptimizer groups the triangles of the level and stripifies each group. Its
\* answer is an oracle, so the model lets the grouping be any partition of the
\* triangles and checks the code around it: the split of an oversized group, the
\* local vertex window of a part, the budget of a part, and the rollback of a
\* level that meshoptimizer rejects.

CONSTANTS Triangles, GroupCount, Budget, IndexLimit

ASSUME Triangles # {}
ASSUME GroupCount \in Nat \ {0}
ASSUME Budget \in Nat \ {0}
ASSUME IndexLimit \in Nat \ {0}

Vertices == 1..(Cardinality(Triangles) + 2)

\* The vertices that one triangle uses.
TriangleVertices == [t \in Triangles |-> {t, t + 1, t + 2}]

\* The vertices that a group of triangles uses, which is its local window.
Window(g) == UNION {TriangleVertices[t] : t \in g}

\* A group fits the budget of one meshlet.
Fits(g) == Cardinality(g) <= Budget

VARIABLES phase, group, pending, parts, windows, meshlets

vars == <<phase, group, pending, parts, windows, meshlets>>

TypeOK ==
  /\ phase \in {"start", "grouped", "split", "packing", "packed", "skipped"}
  /\ group \in [Triangles -> 1..GroupCount]
  /\ pending \subseteq SUBSET Triangles
  /\ parts \subseteq SUBSET Triangles
  /\ windows \subseteq (SUBSET Triangles) \X (SUBSET Vertices)
  /\ meshlets \subseteq SUBSET Triangles

Init ==
  /\ phase = "start"
  /\ group = [t \in Triangles |-> 1]
  /\ pending = {}
  /\ parts = {}
  /\ windows = {}
  /\ meshlets = {}

\* meshoptimizer groups the level. Any partition of the triangles is a possible
\* answer, so the model does not trust the grouping and checks it downstream.
TheGroupsArrive ==
  /\ phase = "start"
  /\ \E gg \in [Triangles -> 1..GroupCount] :
       /\ group' = gg
       /\ pending' = { {t \in Triangles : gg[t] = g} : g \in 1..GroupCount } \ {{}}
  /\ phase' = "grouped"
  /\ UNCHANGED <<parts, windows, meshlets>>

\* push_strips splits an oversized range in half and packs both halves, so a
\* group over the budget becomes two groups.
SplitAnOversizedGroup ==
  /\ phase \in {"grouped", "split", "packing"}
  /\ \E p \in SUBSET Triangles :
       /\ p \in pending
       /\ ~Fits(p)
       /\ Cardinality(p) > 1
       /\ \E a \in SUBSET Triangles :
            /\ a \subseteq p
            /\ a # {}
            /\ a # p
            /\ pending' = (pending \ {p}) \union {a, p \ a}
  /\ phase' = "split"
  /\ UNCHANGED <<group, parts, windows, meshlets>>

\* A group that fits becomes one meshlet. push_part builds the local window from
\* the vertices that the triangles use, remaps the indices into that window, and
\* clears the window before the next part.
PackAPart ==
  /\ phase \in {"grouped", "split", "packing"}
  /\ \E p \in SUBSET Triangles :
       /\ p \in pending
       /\ Fits(p)
       /\ pending' = pending \ {p}
       /\ parts' = parts \union {p}
       /\ windows' = windows \union {<<p, Window(p)>>}
       /\ meshlets' = meshlets \union {p}
  /\ phase' = "packing"
  /\ UNCHANGED <<group>>

\* meshoptimizer rejects the strip of a part. The level is skipped, and every
\* meshlet, bound, index and vertex that it already pushed is rolled back, which
\* is the six truncations that payload.rs performs in one step.
StripifyFails ==
  /\ phase \in {"grouped", "split", "packing"}
  /\ phase' = "skipped"
  /\ pending' = {}
  /\ parts' = {}
  /\ windows' = {}
  /\ meshlets' = {}
  /\ UNCHANGED <<group>>

TheLevelIsPacked ==
  /\ phase \in {"grouped", "split", "packing"}
  /\ pending = {}
  /\ parts # {}
  /\ phase' = "packed"
  /\ UNCHANGED <<group, pending, parts, windows, meshlets>>

Done ==
  /\ phase \in {"packed", "skipped"}
  /\ UNCHANGED vars

Next == TheGroupsArrive \/ SplitAnOversizedGroup \/ PackAPart
        \/ StripifyFails \/ TheLevelIsPacked \/ Done

Spec == Init /\ [][Next]_vars

\* Every triangle of the level lands in exactly one meshlet.
EveryTrianglePackedOnce ==
  phase = "packed" => /\ UNION parts = Triangles
                      /\ \A a, b \in parts : a # b => a \cap b = {}

\* A part never holds more triangles than a meshlet can index.
EveryPartFitsTheBudget == \A p \in parts : Fits(p)

\* The window of a part is exactly the vertices that its triangles use, so no
\* vertex of a part is missing and no vertex of another part leaks into it.
TheWindowIsExact == \A w \in windows : w[2] = Window(w[1])

\* The window of a part fits the index width of a meshlet.
TheWindowFitsTheIndex == \A w \in windows : Cardinality(w[2]) <= IndexLimit

\* A part holds the triangles of one group only, so the split never mixes the
\* answers that meshoptimizer gave.
OneGroupPerPart ==
  \A p \in parts : \E g \in 1..GroupCount : p \subseteq {t \in Triangles : group[t] = g}

\* A level that meshoptimizer rejects leaves no meshlet, bound or index behind.
ASkippedLevelLeavesNothing ==
  phase = "skipped" => parts = {} /\ windows = {} /\ meshlets = {}

====
