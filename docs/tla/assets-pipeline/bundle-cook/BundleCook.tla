---- MODULE BundleCook ----
EXTENDS Naturals, FiniteSets

\* The cook of one bundle.
\*
\* A bundle is one file that holds every asset it needs. The cook reads every
\* bundle config, refuses the whole cook when a root name repeats, and then
\* packs the closure of the roots: every asset that a packed asset asks for
\* joins the one request map, which is keyed by asset id, so an asset is packed
\* once and a mutual reference costs nothing.
\*
\* This proof replaces the two that described the cook before the bundle. Both
\* are deleted, and this comment is where they were:
\*
\* model-cook/ModelCook proved that one glTF source cooked into one Model Asset
\* File: that the Model wrote the row of its Main Asset, that a failed cook wrote
\* no file and kept the old one, that the layout followed the identity of each
\* request, and that two materials that read one texture shared one entry. It
\* fixed MAIN == 0, the zero sentinel, and it proved MainAssetIsWritten, a row
\* that no request produced.
\*
\* model-collection-cook/ModelCollectionCook proved that one glTF source cooked
\* into one Model Collection Asset File: the collection, one Model per surviving
\* child of the source, and the textures that those Models read, with the same
\* Main Asset row and the same request map that bounds the work.
\*
\* Both described a cook that no longer exists. The zero sentinel and the Main
\* Asset rule went with the bundle format, so MAIN == 0 names nothing and
\* MainAssetIsWritten holds of no file that the cook writes. One source is no
\* longer one file: a Bundle Config decides which assets belong together, and
\* the closure of the roots of one bundle is the whole of what a file holds.
\* They are deleted rather than rewritten, because every rule they held is a
\* rule of this proof: the closure of the roots, the request map that bounds the
\* work so a mutual reference terminates, the file that a failure keeps, and the
\* layout that follows from the set of assets and not from the order in which
\* they arrive.
\*
\* Two things the code does that this proof does not model. The collect phase
\* refuses a bundle that declares two roots of one Asset Id, and a processor
\* may name a Member that is not a root, as a Model Collection Asset names its
\* Models. The names of this proof are the names of the roots.

CONSTANTS Fails, OtherNames, HasOldFile

Ids == 1..4
Roots == {1, 4}
Names == {"chair", "table"}

ASSUME Fails \subseteq Ids
ASSUME OtherNames \subseteq Names
ASSUME HasOldFile \in BOOLEAN

\* The name that the bundle config gives each root.
RootName == [i \in Roots |-> IF i = 1 THEN "chair" ELSE "table"]

\* What each asset asks for. Assets 2 and 3 ask for each other.
Deps == [i \in Ids |->
           IF i = 1 THEN {2}
           ELSE IF i = 2 THEN {3}
           ELSE IF i = 3 THEN {2}
           ELSE {}]

\* Every asset that the roots reach.
RECURSIVE Reach(_)
Reach(S) ==
  LET T == S \union UNION {Deps[i] : i \in S}
  IN IF T = S THEN S ELSE Reach(T)

Closure == Reach(Roots)

\* The two ways that a root name can repeat.
DuplicateAmongRoots == \E i, j \in Roots : i # j /\ RootName[i] = RootName[j]
DuplicateWithAnotherBundle == \E i \in Roots : RootName[i] \in OtherNames
Rejected == DuplicateAmongRoots \/ DuplicateWithAnotherBundle

VARIABLES phase, packed, requests, refs, names, table, file

vars == <<phase, packed, requests, refs, names, table, file>>

Pending == requests \ packed

TypeOK ==
  /\ phase \in {"start", "collected", "rejected", "building", "written", "failed", "gone"}
  /\ packed \subseteq Ids
  /\ requests \subseteq Ids
  /\ refs \subseteq Ids
  /\ names \subseteq Names
  /\ table \subseteq Ids
  /\ file \in {"none", "old", "new"}

Init ==
  /\ phase = "start"
  /\ packed = {}
  /\ requests = {}
  /\ refs = {}
  /\ names = {}
  /\ table = {}
  /\ file = (IF HasOldFile THEN "old" ELSE "none")

TheCollectPhaseReadsTheConfigs ==
  /\ phase = "start"
  /\ ~Rejected
  /\ phase' = "collected"
  /\ UNCHANGED <<packed, requests, refs, names, table, file>>

TheCollectPhaseRejectsADuplicateName ==
  /\ phase = "start"
  /\ Rejected
  /\ phase' = "rejected"
  /\ UNCHANGED <<packed, requests, refs, names, table, file>>

YouBeginTheBuild ==
  /\ phase = "collected"
  /\ requests' = Roots
  /\ phase' = "building"
  /\ UNCHANGED <<packed, refs, names, table, file>>

\* One asset is packed. What it asks for joins the one request map, and a
\* request that the map already holds costs nothing.
AnAssetIsPacked ==
  /\ phase = "building"
  /\ \E i \in Ids :
       /\ i \in Pending
       /\ i \notin Fails
       /\ packed' = packed \union {i}
       /\ requests' = requests \union Deps[i]
       /\ refs' = refs \union Deps[i]
  /\ UNCHANGED <<phase, names, table, file>>

AnAssetFails ==
  /\ phase = "building"
  /\ \E i \in Ids : i \in Pending /\ i \in Fails
  /\ phase' = "failed"
  /\ UNCHANGED <<packed, requests, refs, names, table, file>>

\* The name table comes from the configs, the payload table from the drain, so
\* a name whose asset the drain never reached would reach no payload.
TheBundleIsWritten ==
  /\ phase = "building"
  /\ Pending = {}
  /\ phase' = "written"
  /\ names' = {RootName[i] : i \in Roots}
  /\ table' = packed
  /\ file' = "new"
  /\ UNCHANGED <<packed, requests, refs>>

TheConfigLeavesTheProject ==
  /\ phase \in {"collected", "written", "failed", "rejected"}
  /\ phase' = "gone"
  /\ file' = "none"
  /\ UNCHANGED <<packed, requests, refs, names, table>>

Done ==
  /\ phase \in {"written", "failed", "rejected", "gone"}
  /\ UNCHANGED vars

Next == TheCollectPhaseReadsTheConfigs \/ TheCollectPhaseRejectsADuplicateName
        \/ YouBeginTheBuild \/ AnAssetIsPacked \/ AnAssetFails
        \/ TheBundleIsWritten \/ TheConfigLeavesTheProject \/ Done

Spec == Init /\ [][Next]_vars

\* Every name in the name table reaches a payload.
EveryNameIsAPayload ==
  phase = "written" => \A n \in names : \E i \in (table \cap Roots) : RootName[i] = n

\* The payload table is the closure of the roots: nothing is missing and
\* nothing extra is stored.
TheBundleIsTheClosure ==
  phase = "written" => table = Closure

\* No reference leaves the bundle.
NoDanglingRef ==
  phase = "written" => refs \subseteq table

\* Every request that the cook recorded was packed.
EveryRequestIsPacked ==
  phase = "written" => requests \subseteq packed

\* The map bounds the work: only a requested asset is packed, so a mutual
\* reference cannot repeat and the drain ends.
TheMapBoundsTheWork ==
  phase \in {"building", "written"} => packed \subseteq requests

\* A build that fails writes no bundle.
AFailedBuildWritesNothing == phase = "failed" => file # "new"

\* A build that fails keeps the bundle that the last cook wrote.
AFailedBuildKeepsTheOldBundle ==
  phase = "failed" => file = (IF HasOldFile THEN "old" ELSE "none")

\* A repeated root name stops the cook before it writes anything.
ARepeatedNameWritesNothing ==
  phase = "rejected" => file = (IF HasOldFile THEN "old" ELSE "none")

\* A bundle whose config left the project loses its file.
AGoneConfigLosesItsFile == phase = "gone" => file = "none"

====
