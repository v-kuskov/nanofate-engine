---- MODULE ModelCollectionCook ----
EXTENDS Naturals, FiniteSets

\* One glTF source cooked into one Model Collection Asset File: the collection,
\* one Model per surviving child of the unnamed root, and the textures that those
\* Models read.
\*
\* A child whose base name repeats the name of an earlier child is dropped, so
\* Children holds the scene roots of the source and Duplicates the ones that the
\* collection drops.
\*
\* Every request of a Model lands in the request map of the file that holds the
\* collection, so the Cooker packs a texture once even when two Models read it.

CONSTANTS Children, Duplicates, Textures, OldFile

ASSUME Children # {}
ASSUME Duplicates \subseteq Children
ASSUME Duplicates # Children
ASSUME Textures # {}

\* The scene roots that the collection names, in source order.
Survivors == Children \ Duplicates

\* The textures that the materials below one child read.
Reads == [c \in Children |-> {t \in Textures : t <= c}]

\* The row of the Main Asset, which no request produced.
MAIN == 0

ModelRow(c) == c
TextureRow(t) == Cardinality(Children) + t
ROWS == 1..(Cardinality(Children) + Cardinality(Textures))

\* The position of a row in a file whose rows ascend by identity.
SortedOrder == [r \in ROWS |-> Cardinality({s \in ROWS : s < r}) + 1]

VARIABLES phase, models, modelPending, modelPacked, asked, texturePending,
          texturePacked, order, written, disk

vars == <<phase, models, modelPending, modelPacked, asked, texturePending,
          texturePacked, order, written, disk>>

TypeOK ==
  /\ phase \in {"start", "imported", "named", "models", "textures", "assembled", "written", "failed"}
  /\ models \subseteq Children
  /\ modelPending \subseteq models
  /\ modelPacked \subseteq models
  /\ asked \subseteq Textures
  /\ texturePending \subseteq asked
  /\ texturePacked \subseteq asked
  /\ order \in [ROWS -> 1..Cardinality(ROWS)]
  /\ written \in BOOLEAN
  /\ disk \subseteq {MAIN} \union ROWS

Init ==
  /\ phase = "start"
  /\ models = {}
  /\ modelPending = {}
  /\ modelPacked = {}
  /\ asked = {}
  /\ texturePending = {}
  /\ texturePacked = {}
  /\ order = [r \in ROWS |-> 1]
  /\ written = FALSE
  /\ disk = OldFile

YouImport ==
  /\ phase = "start"
  /\ phase' = "imported"
  /\ UNCHANGED <<models, modelPending, modelPacked, asked, texturePending,
                  texturePacked, order, written, disk>>

\* The collection walks the children of the unnamed root in source order, drops
\* a child whose base name repeats an earlier one, and asks for one Model per
\* surviving child. A ref is known the moment the Model is requested.
TheCollectionNamesItsModels ==
  /\ phase = "imported"
  /\ models' = Survivors
  /\ modelPending' = Survivors
  /\ phase' = "named"
  /\ UNCHANGED <<modelPacked, asked, texturePending, texturePacked, order, written, disk>>

\* A Model packs in its own task, and its materials ask for the textures they
\* read. The request lands in the map of this file, so a texture that an earlier
\* Model read is already there.
AModelPacks ==
  /\ phase \in {"named", "models"}
  /\ \E c \in Children :
       /\ c \in modelPending
       /\ modelPending' = modelPending \ {c}
       /\ modelPacked' = modelPacked \union {c}
       /\ asked' = asked \union Reads[c]
       /\ texturePending' = texturePending \union Reads[c]
  /\ phase' = "models"
  /\ UNCHANGED <<models, texturePacked, order, written, disk>>

AModelFails ==
  /\ phase \in {"named", "models"}
  /\ modelPending # {}
  /\ phase' = "failed"
  /\ UNCHANGED <<models, modelPending, modelPacked, asked, texturePending,
                  texturePacked, order, written, disk>>

\* The Cooker drains the map a round at a time, so a texture packs only after
\* every Model of the collection has packed and made its requests.
ATexturePacks ==
  /\ phase \in {"models", "textures"}
  /\ modelPending = {}
  /\ \E t \in Textures :
       /\ t \in texturePending
       /\ texturePending' = texturePending \ {t}
       /\ texturePacked' = texturePacked \union {t}
  /\ phase' = "textures"
  /\ UNCHANGED <<models, modelPending, modelPacked, asked, order, written, disk>>

ATextureFailsToPack ==
  /\ phase \in {"models", "textures"}
  /\ modelPending = {}
  /\ texturePending # {}
  /\ phase' = "failed"
  /\ UNCHANGED <<models, modelPending, modelPacked, asked, texturePending,
                  texturePacked, order, written, disk>>

TheFileAssembles ==
  /\ phase \in {"models", "textures"}
  /\ modelPending = {}
  /\ texturePending = {}
  /\ phase' = "assembled"
  /\ UNCHANGED <<models, modelPending, modelPacked, asked, texturePending,
                  texturePacked, order, written, disk>>

TheFileWrites ==
  /\ phase = "assembled"
  /\ order' = SortedOrder
  /\ written' = TRUE
  /\ disk' = {MAIN}
              \union {ModelRow(c) : c \in modelPacked}
              \union {TextureRow(t) : t \in texturePacked}
  /\ phase' = "written"
  /\ UNCHANGED <<models, modelPending, modelPacked, asked, texturePending, texturePacked>>

Done ==
  /\ phase \in {"written", "failed"}
  /\ UNCHANGED vars

Next == YouImport \/ TheCollectionNamesItsModels
        \/ AModelPacks \/ AModelFails
        \/ ATexturePacks \/ ATextureFailsToPack
        \/ TheFileAssembles \/ TheFileWrites \/ Done

Spec == Init /\ [][Next]_vars

\* Every Model of the collection and every texture that one of them reads names
\* an entry of the file that the cook writes.
Guarantee == written => modelPacked = models /\ texturePacked = asked

\* A cook that fails writes no file.
NoFileOnFailure == phase = "failed" => ~written

\* A cook that fails leaves the Asset File that the earlier cook wrote.
FailureKeepsTheOldFile == phase = "failed" => disk = OldFile

\* Every ref resolves inside the one file that holds the collection.
NoDanglingRef == written =>
  {ModelRow(c) : c \in models} \union {TextureRow(t) : t \in asked} \subseteq disk

\* The collection names only surviving children, and every one of them becomes a
\* Model.
EveryModelIsNamed == modelPacked \subseteq models /\ modelPending \subseteq models

\* A child that the collection drops is never a Model.
DroppedChildIsNoModel == models \cap Duplicates = {}

\* Only a texture that a Model read becomes an entry, because a Model's request
\* is what puts it in the map of this file.
TexturesComeFromModels == texturePacked \subseteq asked

\* The layout of the file follows the identity of the request, never the order
\* in which the Models and the textures pack.
DeterministicLayout == written => order = SortedOrder

\* The written file holds its Main Asset.
MainAssetIsWritten == written => MAIN \in disk

====
