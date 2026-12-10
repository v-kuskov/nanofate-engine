# A Bundle is one file of two tables, addressed by the hash of source and settings

One source file used to cook into one file, and an asset that a source needed but did not own was reached by a reference into another file. A load then walked a graph of files, the cook mirrored the source tree into the output, and one source cooked differently depending on who asked for it. We now cook one Bundle per Bundle Config: one file that holds every asset its Root Assets need. This record fixes the format of that file and the reasons behind it.

## The format

- Two tables. The payload table holds every entry, ascending by Asset Id, each with its offset and its size. The format uses one fixed boundary: every payload, the payload table, and the name table start on a multiple of 4096 bytes. Neither an entry nor an asset type declares an alignment of its own. The name table holds only the named entries, ascending by name, and it is a strict subset of the payload table. No name appears inside a payload.
- A reference is an Asset Type Id and an Asset Id. It has no variant, because no reference leaves its bundle. A read of a reference as the wrong type fails and names both types.
- Self-containment. No reference leaves a bundle. A source that two bundles need is cooked into both.
- The Asset Id is a 128-bit hash of the project-relative path of the source, or of the bytes of the content that a processor holds, together with the canonical text of the Processor Settings. The hash carries no part of its own for the name of the processor: the canonical text names the processor first, so the id tells two processors apart through the settings that the one settings type of each declares.
- A Root Asset name is unique across the project, so the game asks for a name and receives exactly one asset. The cook treats a name as an opaque string: it checks uniqueness, the character set and the length, and it parses nothing.
- The address grammar for an asset inside a bundle belongs to the runtime and not to the cook. The cook writes the name that a config or a processor gives, and it asks nothing about the shape of that name.
- A Root Asset name is ASCII and at most 1024 characters. The name table records the length of a name in bytes, and an ASCII character takes one byte, so that length is the character count, and a reader checks it against the limit without a decode of the name. The layout refuses a name that breaks either rule, and so does the open of a file, because a file is external data. The rule covers the name table alone: a string inside a payload, such as the name of a mesh, takes any length.
- The format version is bumped, so an older file fails to open instead of being read as this format.
- The shape of a Bundle Config. The file holds `version = 1`, then one `[[root]]` table per Root Asset with `name` and a project-relative `source`, and then the settings block of that root:

  ```toml
  version = 1

  [[root]]
  name = "hero"
  source = "content/hero.gltf"

  [root.settings.model]
  root = "body"
  ```

  The name of the settings block is the name of the processor, so the block selects the processor and no extension table is consulted. A block gives the fields of one settings type, and a field that the block leaves out holds the default of that type. A root with no block, or with two blocks, is an error, because nothing then names one processor.

## Consequences

- The hash is sound only under two conditions, and both are invariants rather than conveniences. One settings type belongs to exactly one processor, so two processors cannot share one settings type and give two different assets one id; the Processor Registry claims each settings type once, so a second claim does not build. And the canonical text of one settings type differs from the canonical text of every other, so two settings types that declared the same fields with the same values still give two ids; the text names the processor first, which is what makes that hold. Without both, one source would produce two assets with one id and one of them would read the entry of the other.
- Two cooks of the same content write identical bytes, because the payload table follows from the set of ids and not from the order in which requests arrive.
- Two Members that reference each other are legal and terminate. The request map of the bundle deduplicates by Asset Id, so a request that the map already holds costs nothing. Cycle detection and the stack it read are gone.
- The zero sentinel and the Main Asset rule are gone. No id means anything other than an asset.
- A bundle that fails to cook leaves the file of the previous cook in place, so one broken source does not stop the game from running.
- The name of a Model of a Model Collection Asset is stored twice: once in the payload of the collection and once in the name table. We accept that redundancy for now.
- The request map bounds a cycle, but it does not bound a processor that invents a new settings value on every call. That residual is recorded and not designed around.
- A bundle holds a copy of every asset it needs, so a source that many bundles need costs bytes in each of them.
- A cooked asset carries data and the metadata that a reader needs to read that data, and never Processor Settings. Settings only carry a decision from a Bundle Config to a processor, so a reader never decides again what the cook already decided.
- Part of ADR-0003 stands. 0003 decided that a Model is its own asset type and that a Model Collection Asset holds several of them. Both decisions stand. The collection survives and it now names its Models as Members of the bundle, so the game addresses one Model of one source without loading the rest of it. What 0003 loses is its premise that one source is one file: a source now reaches the output through a Bundle Config, so a collection is no longer the way to keep one source in one file.

## Considered options

- The content-to-asset mirror. The output path mirrored the path of the source file. We rejected it because the configs decide which assets belong together, so the output layout follows from the configs and not from the layout of the sources. The mirror also forced the pipeline to keep a second tree in step, and it could not express a set of assets that must load as one unit. A source that no config names now has no file, and a config that leaves the project loses its file.
- The config chain with defaults and rules. A config at the root of the content tree supplied the defaults, a config below it overrode them, and a rule could override the processor that the extension selected. We rejected it because it changed the identity of an asset behind the author's back, and it made the config module the largest module of the crate. The settings block now names the processor, so the author states no fact twice.
- The extension table. It mapped the extension of a source to a processor, and the Processor Registry did not own it, so one fact had two owners that agreed by string. We deleted it. The settings block of a Root Asset selects the processor.
- The purpose override. One source could cook at two purposes: one named asset and one embedded copy, and the cook reported the difference as a warning. We rejected it because the difference is an addressable fact and not a defect. A second variant is now a second entry with its own settings and its own id.
