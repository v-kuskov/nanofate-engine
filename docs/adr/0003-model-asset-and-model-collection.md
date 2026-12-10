# A Model is its own asset type, and not a range inside one payload

One source file used to cook into one geometry payload that held every model of the scene in one set of vertex, mesh, material, and collider tables, and each model was a range of those tables. A model could not load alone, its ranges pointed into the tables of its parent, and a payload could not pack in parallel because every range depended on the count of the tables above it. We now cook one Model into one Model Asset, with its own vertices, its own material table, its own image Asset Refs, its own Collision Groups, and its own Node tree, whose node 0 is the root. The old geometry payload is deleted, so no compatibility layer survives and no second path packs a Model.

## Consequences

A source that must stay one file holds several Model Assets, which is the job of the Model Collection Asset. Both shapes call one function that cooks a Model from a content Node, so they cannot disagree about how a Model is made. A Model Asset is normalized to the origin: node 0 carries an identity transform, the rotation and scale of the Node that the processor selected move onto its children, and its translation is dropped, so a piece of a modular asset keeps its authored orientation and size and the game decides where it goes.

## Status

Partly superseded by ADR-0004. The Model Asset and the Model Collection Asset stand. The premise that one source is one file does not.
