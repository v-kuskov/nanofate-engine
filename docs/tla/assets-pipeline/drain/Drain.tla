---- MODULE Drain ----
EXTENDS Naturals, FiniteSets

\* The drain of one Bundle: four rules that a correct cook holds.
\*
\* The cook packs the Root Assets, and it then drains the request set of the
\* Bundle until no request pends and no Task packs one. A Task that packs a
\* Member records the requests of that Member into the same set that the drain
\* reads, so a request can arrive while a Task packs the id that the request
\* names.
\*
\* The model states one design, the one that shipped. The set claims the id of a
\* request before it inserts the request, so a second request of that id enters
\* no set, and a part claims its id as well. That claim is the rule that keeps a
\* duplicate out, and commit 7b2f550 added it.
\*
\* The five rules, one per concern, so that a failure names the concern:
\*
\*   EveryNeededAssetIsPacked   the Bundle holds every asset that a Root Asset
\*                              or a Task asked for.
\*   OnePartPerId               no Asset Id ever has two parts.
\*   OneBakePerId               the drain starts one Task per Asset Id at most
\*                              once, for the whole cook.
\*   EveryReferenceResolves     every reference that a part holds names a part
\*                              of the same Bundle, so a reader loads it.
\*   DeterministicParts         the parts follow from the config alone, and not
\*                              from the order in which the Tasks ran.
\*
\* OnePartPerId and OneBakePerId stand apart. Two Tasks can pack one id and only
\* one part survive, which holds one part per id while the cook packs the same
\* bytes twice, and a BC7 texture costs a minute.
\*
\* A config holds every rule at one, two and three Workers. The report records
\* the mutants that refute each rule, which are throwaway copies outside this
\* directory and are not part of the model.
\*
\* What this model leaves out:
\*
\*   The termination and the fairness of the Executor. The model states no
\*   liveness rule and no fairness condition. It lets each Task settle or ask at
\*   any time, so a schedule that never settles a Task reaches no end state, and
\*   the model says nothing about it. The end of a Bundle is the rule of the
\*   request set: Requests::next returns None when no request pends and no Task
\*   packs one. That rule is TheDrainEnds. That the Executor runs every Task at
\*   some time is an assumption of the Executor, not a rule of the request set.
\*
\*   The failure and the panic paths. Requests::settle keeps the first reason and
\*   the first panic payload, poll_next reports one of them after the Tasks that
\*   still pack a request settle, and a Task that panics still ends its flight.
\*   Every Task here settles a part, so no config reaches a failure.
\*
\*   The name that a part carries. A part is one unit here. The rule that one
\*   name reaches one part is the rule of
\*   docs/tla/assets-pipeline/bundle-layout/BundleLayout.
\*
\*   The order of the requests. The code takes the lowest pending id first, which
\*   decides the order of the entries of the file and no rule that this model
\*   states. The model takes any pending id, so it explores more schedules than
\*   the code runs, and a rule that holds here holds for the code as well.
\*
\*   The bytes of a reference. A reference is one Asset Id here. The code writes
\*   an index into the payload table, and a wrong index names a part that the
\*   Bundle holds but that the part does not mean. This model checks that the id
\*   resolves, not that the payload of that id is the one the part needs.
\*
\*   The other Bundles of one cook. Each Bundle holds its own request set, so the
\*   work of one Bundle is the work of this model.

CONSTANTS Workers

ASSUME Workers \in 1..8

Ids == {1, 2, 3, 4}
Roots == {1}

\* What each asset asks for. Assets 2 and 3 ask for each other, and asset 4 asks
\* for nothing, so the model reaches several schedules.
Deps == [i \in Ids |->
           IF i = 1 THEN {2, 4}
           ELSE IF i = 2 THEN {3}
           ELSE IF i = 3 THEN {2}
           ELSE {}]

\* Every asset that the Roots reach.
RECURSIVE Reach(_)
Reach(S) ==
  LET T == S \union UNION {Deps[i] : i \in S}
  IN IF T = S THEN S ELSE Reach(T)

Closure == Reach(Roots)

\* The parts that the Bundle holds when the drain ends: one per id of the
\* closure, and none for any other id.
ClosureParts == [i \in Ids |-> IF i \in Closure THEN 1 ELSE 0]

VARIABLES phase, pending, claimed, parts, inFlight, bakes, requested, refs

vars == <<phase, pending, claimed, parts, inFlight, bakes, requested, refs>>

\* The ids that a request for "S" adds to the request set. The claim refuses an
\* id that it holds, so a request of an answered id enters no set.
Admits(S) == S \ claimed

\* The Tasks that pack an id at this state, one token per Task.
Flying == UNION {{<<i, n>> : n \in 1..inFlight[i]} : i \in Ids}

InFlightCount == Cardinality(Flying)

\* The ids that a part answers.
Packed == {i \in Ids : parts[i] > 0}

TypeOK ==
  /\ phase \in {"start", "draining", "drained"}
  /\ pending \subseteq Ids
  /\ claimed \subseteq Ids
  /\ parts \in [Ids -> 0..Workers]
  /\ inFlight \in [Ids -> 0..Workers]
  /\ InFlightCount <= Workers
  /\ bakes \in [Ids -> Nat]
  /\ requested \subseteq Ids
  /\ refs \in [Ids -> SUBSET Ids]

Init ==
  /\ phase = "start"
  /\ pending = {}
  /\ claimed = {}
  /\ parts = [i \in Ids |-> 0]
  /\ inFlight = [i \in Ids |-> 0]
  /\ bakes = [i \in Ids |-> 0]
  /\ requested = {}
  /\ refs = [i \in Ids |-> {}]

\* A Root Asset packs its part, and the requests of that Root Asset join the
\* set. The part holds one reference per request of that Root Asset. The Root
\* Asset answers its own id, so the claim of that id holds before the drain
\* starts, and a request of that id enters no set.
ARootAssetAnswersItsId ==
  /\ phase = "start"
  /\ \E i \in Roots :
       /\ parts[i] = 0
       /\ parts' = [parts EXCEPT ![i] = @ + 1]
       /\ pending' = pending \union Admits(Deps[i])
       /\ requested' = requested \union Deps[i]
       /\ refs' = [refs EXCEPT ![i] = @ \union Deps[i]]
       /\ claimed' = claimed \union {i} \union Admits(Deps[i])
       /\ phase' = IF \A k \in Roots \ {i} : parts[k] > 0
                     THEN "draining"
                     ELSE "start"
  /\ UNCHANGED <<inFlight, bakes>>

\* The drain gives a pending id to a Task, and that Task packs it. The drain
\* starts a Task for whatever the set gives it, and it takes the lowest pending
\* id first. The model takes any pending id.
TheDrainTakesARequest ==
  /\ phase = "draining"
  /\ InFlightCount < Workers
  /\ \E i \in pending :
       /\ pending' = pending \ {i}
       /\ inFlight' = [inFlight EXCEPT ![i] = @ + 1]
       /\ bakes' = [bakes EXCEPT ![i] = @ + 1]
  /\ UNCHANGED <<phase, claimed, parts, requested, refs>>

\* A Task that packs "i" asks for an id that "i" needs. The request joins the
\* set when no claim refuses it, and the part of "i" holds a reference to that
\* id. A Task asks any number of times, so it asks again for an id that it
\* already asked for.
ATaskRequestsAnId ==
  /\ phase = "draining"
  /\ \E i \in Ids : \E j \in Deps[i] :
       /\ inFlight[i] > 0
       /\ pending' = pending \union Admits({j})
       /\ claimed' = claimed \union Admits({j})
       /\ requested' = requested \union {j}
       /\ refs' = [refs EXCEPT ![i] = @ \union {j}]
  /\ UNCHANGED <<phase, parts, inFlight, bakes>>

\* A Task answers its request with a part, and the set ends the flight of that
\* request. The part holds the references that the Task recorded, and it claims
\* the id, so a request of that id enters no set. A Task records every request
\* of its Member before it returns the part, so it settles only after its own
\* requests entered the set.
ATaskSettles ==
  /\ phase = "draining"
  /\ \E i \in Ids :
       /\ inFlight[i] > 0
       /\ Deps[i] \subseteq requested
       /\ inFlight' = [inFlight EXCEPT ![i] = @ - 1]
       /\ parts' = [parts EXCEPT ![i] = @ + 1]
       /\ pending' = pending \ {i}
       /\ claimed' = claimed \union {i}
  /\ UNCHANGED <<phase, bakes, requested, refs>>

\* No request pends and no Task packs one, so the Bundle holds every part that
\* it needs. This is the rule of Requests::next, which returns None here.
TheDrainEnds ==
  /\ phase = "draining"
  /\ pending = {}
  /\ InFlightCount = 0
  /\ phase' = "drained"
  /\ UNCHANGED <<pending, claimed, parts, inFlight, bakes, requested, refs>>

Done ==
  /\ phase = "drained"
  /\ UNCHANGED vars

Next == ARootAssetAnswersItsId \/ TheDrainTakesARequest
        \/ ATaskRequestsAnId \/ ATaskSettles \/ TheDrainEnds \/ Done

Spec == Init /\ [][Next]_vars

\* The Bundle holds every asset that a Root Asset or a Task asked for.
EveryNeededAssetIsPacked ==
  phase = "drained" => requested \subseteq Packed

\* One Asset Id never has two parts.
OnePartPerId == \A i \in Ids : parts[i] <= 1

\* The drain starts one Task per Asset Id at most once, for the whole cook. This
\* rule stands apart from OnePartPerId: two Tasks can pack one id and only one
\* part survive, which holds one part per id while it packs the same bytes
\* twice.
OneBakePerId == \A i \in Ids : bakes[i] <= 1

\* Every reference that a part holds names a part of the same Bundle. A part
\* with a reference that no part answers is a Bundle that a reader cannot load.
EveryReferenceResolves ==
  phase = "drained" => \A i \in Ids : refs[i] \subseteq Packed

\* The parts follow from the config alone, and not from the order in which the
\* Executor ran the Tasks: every id that the Roots reach has one part, and no
\* other id has a part. This is the form that BundleCook uses for the closure of
\* the Roots, TheBundleIsTheClosure.
DeterministicParts == phase = "drained" => parts = ClosureParts

====
