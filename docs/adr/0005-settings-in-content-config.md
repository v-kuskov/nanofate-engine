# Import settings live in content config, not in the asset file

An asset file is a final artefact. It holds no settings and no record of the sources that produced it. The settings that produce an asset live in `assets.toml` files in the content tree. The config at `content/assets.toml` is required. A directory below it may hold one, and its values override the values of the config above it. A config holds a default block for its subtree and ordered glob rules, where the last rule that matches wins. An entry names the processor and gives it its settings. The extension table is the base layer, so a source file that no rule matches still cooks.

The alternative was to store the settings in the asset file. The processor would then read the file that it is about to write, and a change to one setting would rewrite a final artefact that the game reads. It would also put edit-time data into a file that ships.

The other alternatives were a central project database and a sidecar file per asset. We rejected the database because it is one file that every edit conflicts on, and a second truth beside the assets. We rejected the sidecar because two files then describe one asset and can drift.

The path of an asset file is a fixed mirror of the path of its content source, with the extension replaced by `asset`. The alternative was a config field that sets the output path. We rejected it because the output tree would then no longer follow from the input tree.

## Consequences

- An asset file alone cannot be cooked again. A new cook needs the content tree and its config.
- A ref to another file names that file by virtual path, so a rename of a content file changes the path of its asset file and breaks every ref to it.
- An image inside a source file has no path, so no rule reaches it. The processor names the Image Asset Format that it wants and passes the Image Content that it read, and the cooker processes that content into a Subasset.
- Nothing records what a file was cooked from, so no cook can tell that a file is stale. Tracking staleness needs a record outside the output tree, and it is not part of this decision.
- The mirror is not injective. `bar.gltf` and `bar.png` both mirror to `bar.asset`, so the cooker keeps the set of output paths and fails with an error that names both sources.
- A source that another source references is still a source of its own, so the cook writes an asset file for it as well as a copy inside the file that references it. A rule may set `cook = false` to keep a file readable as a dependency and stop it from being a source of its own.
- A source that neither the extension table nor a rule names is ignored, and the cook report carries how many the cook ignored, so the content tree may hold a note or a licence. The cooker returns the report, and the tool that runs the cook prints it.
- A content name outside the character set of a Virtual Path cannot be read at all, because the importer takes a Virtual Path. The cooker validates every name it walks and reports the ones it cannot read. A symlink is read through, so the content root is not a confinement boundary: a link inside the content tree may name a file outside it.
