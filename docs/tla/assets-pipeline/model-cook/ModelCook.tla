---- MODULE ModelCook ----
EXTENDS Naturals, FiniteSets

\* One glTF source cooked into one Model Asset File.
\*
\* The source has scene roots, which are the children of its unnamed root, and
\* the materials below a scene root read textures. A texture has one identity,
\* which follows from the bytes of its blob and not from the material that reads
\* it, so two materials that read one texture ask for one entry.
\*
\* The Processor Settings name the root to cook: 0 cooks the whole scene, a
\* number of Roots cooks that scene root, and NoSuchRoot names no scene root, so
\* the cook fails.

CONSTANTS Roots, Textures, OldFile

ASSUME Roots # {}
ASSUME Textures # {}
ASSUME \A c \in Roots : c # 0

WholeScene == 0
NoSuchRoot == 99
Settings == Roots \union {WholeScene, NoSuchRoot}

\* The row of the Main Asset, which no request produced.
MAIN == 0

\* The textures that the materials below one scene root read.
Reads == [c \in Roots |-> {t \in Textures : t <= c + 1}]

\* The textures that the materials of the Model read.
ReadOf(r) == IF r = WholeScene THEN UNION {Reads[c] : c \in Roots} ELSE Reads[r]

\* The position of a row in a file whose rows ascend by identity.
Rank(t) == Cardinality({u \in Textures : u < t})
SortedOrder == [t \in Textures |-> Rank(t) + 1]

VARIABLES setting, phase, root, refs, pending, packed, order, placed, written, disk

vars == <<setting, phase, root, refs, pending, packed, order, placed, written, disk>>

TypeOK ==
  /\ setting \in Settings
  /\ phase \in {"start", "imported", "selected", "cooked", "assembled", "written", "failed"}
  /\ root \in Roots \union {WholeScene}
  /\ refs \subseteq Textures
  /\ pending \subseteq refs
  /\ packed \subseteq refs
  /\ order \in [Textures -> 1..Cardinality(Textures)]
  /\ placed \in BOOLEAN
  /\ written \in BOOLEAN
  /\ disk \subseteq {MAIN} \union Textures

Init ==
  /\ setting \in Settings
  /\ phase = "start"
  /\ root = WholeScene
  /\ refs = {}
  /\ pending = {}
  /\ packed = {}
  /\ order = [t \in Textures |-> 1]
  /\ placed = FALSE
  /\ written = FALSE
  /\ disk = OldFile

\* The importer reads the source: the unnamed root, its children, and the
\* textures that the materials read. The scene roots carry the placement that
\* their author gave them.
YouImport ==
  /\ phase = "start"
  /\ phase' = "imported"
  /\ placed' = TRUE
  /\ UNCHANGED <<setting, root, refs, pending, packed, order, written, disk>>

YouCookTheWholeScene ==
  /\ phase = "imported"
  /\ setting = WholeScene
  /\ root' = WholeScene
  /\ phase' = "selected"
  /\ UNCHANGED <<setting, refs, pending, packed, order, placed, written, disk>>

YouCookOneRoot ==
  /\ phase = "imported"
  /\ setting \in Roots
  /\ root' = setting
  /\ phase' = "selected"
  /\ UNCHANGED <<setting, refs, pending, packed, order, placed, written, disk>>

YouNameARootThatIsNotThere ==
  /\ phase = "imported"
  /\ setting = NoSuchRoot
  /\ phase' = "failed"
  /\ UNCHANGED <<setting, root, refs, pending, packed, order, placed, written, disk>>

\* The Model is built from the chosen Node, which becomes node 0 of the Model
\* with no placement of its own. Its materials ask for the textures they read,
\* and one texture is one request.
TheModelCooks ==
  /\ phase = "selected"
  /\ refs' = ReadOf(root)
  /\ pending' = ReadOf(root)
  /\ placed' = FALSE
  /\ phase' = "cooked"
  /\ UNCHANGED <<setting, root, packed, order, written, disk>>

TheModelDoesNotCook ==
  /\ phase = "selected"
  /\ phase' = "failed"
  /\ UNCHANGED <<setting, root, refs, pending, packed, order, placed, written, disk>>

ATexturePacks ==
  /\ phase = "cooked"
  /\ \E t \in Textures :
       /\ t \in pending
       /\ pending' = pending \ {t}
       /\ packed' = packed \union {t}
       /\ UNCHANGED <<setting, phase, root, refs, order, placed, written, disk>>

ATextureFailsToPack ==
  /\ phase = "cooked"
  /\ pending # {}
  /\ phase' = "failed"
  /\ UNCHANGED <<setting, root, refs, pending, packed, order, placed, written, disk>>

TheFileAssembles ==
  /\ phase = "cooked"
  /\ pending = {}
  /\ phase' = "assembled"
  /\ UNCHANGED <<setting, root, refs, pending, packed, order, placed, written, disk>>

TheFileWrites ==
  /\ phase = "assembled"
  /\ order' = SortedOrder
  /\ written' = TRUE
  /\ disk' = {MAIN} \union packed
  /\ phase' = "written"
  /\ UNCHANGED <<setting, root, refs, pending, packed, placed>>

Done ==
  /\ phase \in {"written", "failed"}
  /\ UNCHANGED vars

Next == YouImport \/ YouCookTheWholeScene \/ YouCookOneRoot \/ YouNameARootThatIsNotThere
        \/ TheModelCooks \/ TheModelDoesNotCook
        \/ ATexturePacks \/ ATextureFailsToPack
        \/ TheFileAssembles \/ TheFileWrites \/ Done

Spec == Init /\ [][Next]_vars

\* Every ref of the Model names an entry of the file that the cook writes.
Guarantee == written => packed = refs

\* A cook that fails writes no file.
NoFileOnFailure == phase = "failed" => ~written

\* A cook that fails leaves the Asset File that the earlier cook wrote.
FailureKeepsTheOldFile == phase = "failed" => disk = OldFile

\* The layout of the file follows the identity of the request, never the order
\* in which the parts arrive.
DeterministicLayout == written => order = SortedOrder

\* No entry answers a request that the content did not make.
NoExtraEntry == packed \subseteq refs

\* Two materials that read one texture share one entry.
OneEntryPerTexture == written => Cardinality(packed) = Cardinality(refs)

\* Node 0 of the Model carries no placement, because the game decides where the
\* Model stands.
RootCarriesNoPlacement == phase \in {"cooked", "assembled", "written"} => ~placed

\* The written file holds its Main Asset.
MainAssetIsWritten == written => MAIN \in disk

====
