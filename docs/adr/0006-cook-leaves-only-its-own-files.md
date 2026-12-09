# A cook leaves only the asset files that it wrote

The Output Tree holds exactly the Asset Files that one cook produced. When a cook succeeds, every file below the output root is the Asset File of a source that this cook cooked, and no other file is there. The cook collects the path of every Asset File it writes, then walks the output root and removes every file that is not in that set.

The alternative was to remove an Asset File per source, at the moment the source is walked: a source that failed loses its file, and a source whose rule says `cook = false` loses its file. That handles the two cases the cook can see and misses the one it cannot. A source that was deleted or renamed is not walked at all, so nothing removes the Asset File it left behind, and the game loads an asset that no source produces. The author sees it weeks later. A rule about one source cannot express a property of the tree.

The set is what the cook wrote, not what it planned to write. A source that fails to cook loses the Asset File of an earlier cook, because this cook wrote no file for it. That is the same rule as a deleted source and it keeps the tree honest: after a cook, a file is either current or absent.

We rejected a manifest of expected paths. A manifest is a second record of the tree that can disagree with the tree, and it has to be written, versioned and validated. The tree itself is already the record: walk it, compare it with what this cook wrote, and remove the difference.

## Consequences

- A cook that cannot walk the content tree does not sweep. A config that does not resolve stops the walk before any Task spawns, and a sweep at that point would delete every Asset File the tree holds. The sweep runs only when the walk finished.
- A removal that fails makes the cook answer an error, because the tree then holds a file that this cook did not write and the invariant does not hold. The error names the file.
- A removal failure never replaces the error of a source. A source that failed keeps its own error, with its source and its config, and the removal is reported beside it.
- A source that fails costs its old Asset File. The game then fails at load instead of playing a stale asset, which is the trade this decision makes on purpose.
- The sweep removes files only. It never removes a directory, because the invariant is about assets and a directory holds none. A directory source therefore leaves an empty directory in place.
- Two content roots may not share one output root. Each cook would remove the other's files, because neither knows what the other wrote. One output root belongs to one content root.
- The cost is one walk of the output tree per cook, which is linear in the number of files.
