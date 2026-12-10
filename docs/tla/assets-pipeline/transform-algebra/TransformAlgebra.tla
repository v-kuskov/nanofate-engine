---- MODULE TransformAlgebra ----
EXTENDS Naturals, Integers, FiniteSets

\* The transform algebra of a Model cook.
\*
\* A Node carries a transform: a translation, a rotation from the quarter-turn
\* group about z, and a scale per axis. The cook makes node 0 of the Model carry
\* no transform, and moves the rotation and the scale that the chosen content
\* Node has in the content's world space onto its children. It drops the
\* translation, because the game decides where the Model stands.
\*
\* The family here is the integer one: quarter turns and integer scales. A
\* rotation outside it, such as the one that shears a non-uniform scale, needs
\* rational entries and lies outside this model.

CONSTANTS Children

ASSUME Children # {}

\* The chosen Node of the content: where it stands, how it turns and how it
\* scales. The scale is not uniform, so the model holds the case that the cook
\* must decide about.
RootT == <<3, -2, 5>>
RootR == 1
RootS == <<2, 1, 1>>

\* The vertices of the mesh. A config file holds no tuple, so the model defines
\* them here.
Vertices == {<<0, 0, 0>>, <<1, 0, 0>>, <<0, 1, 0>>, <<0, 0, 1>>, <<2, -1, 3>>}

Rots == 0..3
Scales == {<<1, 1, 1>>, <<2, 1, 1>>, <<1, 2, 1>>, <<1, 1, 2>>,
           <<2, 2, 1>>, <<2, 1, 2>>, <<1, 2, 2>>, <<2, 2, 2>>}

\* The local transform of a child of the chosen Node. Each child carries its own
\* placement, and its scale is uniform, so the scale of the chosen Node is the
\* only non-uniform one in the model.
Locals == [c \in Children |-> [t |-> <<c, 0, 0>>, r |-> c - 1, s |-> <<1, 1, 1>>]]

Zero == <<0, 0, 0>>
Unplaced == [t |-> Zero, r |-> 0, s |-> <<1, 1, 1>>]
Root == [t |-> RootT, r |-> RootR, s |-> RootS]

Add(a, b) == <<a[1] + b[1], a[2] + b[2], a[3] + b[3]>>
Sub(a, b) == <<a[1] - b[1], a[2] - b[2], a[3] - b[3]>>
Scale3(s, v) == <<s[1] * v[1], s[2] * v[2], s[3] * v[3]>>

Rotate(r, v) ==
  CASE r = 0 -> v
    [] r = 1 -> <<-v[2], v[1], v[3]>>
    [] r = 2 -> <<-v[1], -v[2], v[3]>>
    [] r = 3 -> <<v[2], -v[1], v[3]>>

Apply(tr, v) == Add(tr.t, Rotate(tr.r, Scale3(tr.s, v)))

\* Where a vertex of a child stands in the content.
World(c, v) == Apply(Root, Apply(Locals[c], v))

\* Where the same vertex stands in the Model: node 0 carries no transform, and
\* the child carries the rotation and the scale of the chosen Node in front of
\* its own local transform.
Normalized(c, v) == Rotate(RootR, Scale3(RootS, Apply(Locals[c], v)))

Basis == {<<1, 0, 0>>, <<0, 1, 0>>, <<0, 0, 1>>}

\* The placement of a child is a translation, a rotation and a scale again when
\* some rotation and some scale give the same images of the basis.
Expressible(c) ==
  \E r \in Rots, s \in Scales :
    \A v \in Basis : Rotate(r, Scale3(s, v)) = Sub(Normalized(c, v), Normalized(c, Zero))

Uniform(s) == s[1] = s[2] /\ s[2] = s[3]

\* The test that plan.rs makes: a non-uniform scale above a child that rotates.
Detected(c) == ~Uniform(RootS) /\ Locals[c].r # 0

VARIABLES phase, rootTransform, moved, warned, mesh

vars == <<phase, rootTransform, moved, warned, mesh>>

TypeOK ==
  /\ phase \in {"start", "read", "chosen", "moving", "normalized"}
  /\ rootTransform \in {Root, Unplaced}
  /\ moved \subseteq Children
  /\ warned \in BOOLEAN
  /\ mesh = Vertices

Init ==
  /\ phase = "start"
  /\ rootTransform = Root
  /\ moved = {}
  /\ warned = FALSE
  /\ mesh = Vertices

YouReadTheContent ==
  /\ phase = "start"
  /\ phase' = "read"
  /\ UNCHANGED <<rootTransform, moved, warned, mesh>>

YouChooseTheRoot ==
  /\ phase = "read"
  /\ rootTransform' = Root
  /\ phase' = "chosen"
  /\ UNCHANGED <<moved, warned, mesh>>

\* Node 0 of the Model carries no placement.
Node0LosesItsPlacement ==
  /\ phase = "chosen"
  /\ rootTransform' = Unplaced
  /\ moved' = {}
  /\ phase' = "moving"
  /\ UNCHANGED <<warned, mesh>>

\* One child takes the rotation and the scale of the chosen Node in front of its
\* own local transform. The translation of the chosen Node is dropped.
YouMoveAChild ==
  /\ phase = "moving"
  /\ \E c \in Children :
       /\ c \notin moved
       /\ moved' = moved \union {c}
       /\ warned' = (warned \/ Detected(c))
  /\ phase' = "moving"
  /\ UNCHANGED <<rootTransform, mesh>>

TheModelIsNormalized ==
  /\ phase = "moving"
  /\ moved = Children
  /\ phase' = "normalized"
  /\ UNCHANGED <<rootTransform, moved, warned, mesh>>

Done ==
  /\ phase = "normalized"
  /\ UNCHANGED vars

Next == YouReadTheContent \/ YouChooseTheRoot \/ Node0LosesItsPlacement
        \/ YouMoveAChild \/ TheModelIsNormalized \/ Done

Spec == Init /\ [][Next]_vars

\* Every vertex of a moved child stands where it stood in the content, less the
\* translation of the chosen Node. The shape and the orientation survive, and
\* only the origin moves.
ShapeIsKept ==
  \A c \in moved : \A v \in Vertices : Normalized(c, v) = Sub(World(c, v), RootT)

\* Node 0 of the Model carries no placement.
Node0IsUnplaced == phase \in {"moving", "normalized"} => rootTransform = Unplaced

\* The cook rewrites node transforms and never vertex data.
VerticesAreUnchanged == mesh = Vertices

\* When the cook does not warn, the placement of the child is a translation, a
\* rotation and a scale again, so no shape ships silently wrong.
NoSilentWrongShape == \A c \in Children : ~Detected(c) => Expressible(c)

\* The cook warns whenever a child cannot keep its own transform.
TheWarningIsRaised ==
  phase = "normalized" => warned = (\E c \in Children : Detected(c))

\* No rotation of the integer family shears a non-uniform scale, because every
\* integer rotation is a signed permutation of the axes and a permutation of a
\* diagonal scale is another diagonal scale. Every placement of this model is
\* therefore a translation, a rotation and a scale again, and the warning of the
\* cook is sound but not tight: it fires on a child that the cook could have
\* expressed. A rotation that shears needs rational entries, which a TLA+ model
\* of integers cannot hold.
TheIntegerFamilyNeverShears == \A c \in Children : Expressible(c)

====
