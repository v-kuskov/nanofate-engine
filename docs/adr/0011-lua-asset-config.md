# The Asset Script declares the Bundles of a project

The project used one TOML Bundle Config per Bundle, under `bundles`. To enumerate files, derive entries and supply defaults, we needed globs, patterns and rules in the cook tool. We removed the format. The project root holds the Asset Script, `assets.lua` by default, and `build-scripts`, the directory of Build Scripts. The cook program takes a parameter that names any build script to use as the Asset Script in place of `assets.lua`. A cook executes the Asset Script once, in a fresh Lua state, before it does any other work. The script declares Mounts and Bundles; the cook turns those declarations into its plan. The TOML parser and the `bundles` directory are gone.

## The script

- The Asset Script is `assets.lua` at the project root. The cook program accepts a parameter that names another build script to use in its place.
- The cook runs the Asset Script once, in a fresh Lua state, with the process current directory at the project root, and one global `DEBUG` that equals whether the Cook Mode is Debug.
- A script has the standard library and the file system, and no limitation on accessible libraries. It has no access to the VFS. Its work is to say which files become assets, not to read them through the VFS.
- `mount(point, path)` adds the given real path to the given VFS point. The VFS validates the declaration. The mount of the project root at `/` stays, because it also serves the Output Tree.
- `build(name, map)` declares one Bundle with the Bundle Name `name`, which is an asset bundle name and not a path. The keys of the map are Root Asset names, and the values are Root Declarations.
- A Build Script is a Lua module under `build-scripts`. The Asset Script reaches one through `require`; `package.path` includes the `build-scripts` directory. No script loads by itself. A Build Script is where a default value and a derivation live, for example a `texture` function that returns a Root Declaration.
- A syntax error, a runtime error, a rejected declaration, a repeated Root Asset name or a source that does not resolve stops the run with an error, before it writes any file and before the sweep. The old output stays as it was.
- The cook records the declarations as data and drops the Lua state before it starts the cook proper. No processor calls back into Lua.

## The Root Declaration

- A Root Declaration is a flat table with two reserved keys and the Processor Settings of the processor: `source`, a Virtual Path in the namespace that the Mounts form, and `cook`, a processor of the Processor Registry. `Cook` names the processors. The Asset Type Id follows from the registry entry of `cook`, so the author states no second fact. A Root Declaration has no `type` field.
- `source` and `cook` are reserved keys, so no Processor Settings field carries either name.
- The table has no pattern and no rule, and the extension of a source selects nothing in the cook.
- Every setting is stated. The Processor Registry keeps the type, the fields and the constructor of each settings type and no default. A missing field, an unknown field and a value of the wrong type fail the run with an error. Only the Asset Script and its Build Scripts hold defaults.
- The declarations are resolved and checked after the script completes, because a `mount` call that comes after a `build` call still declares the Mount that serves it.

## Cook Mode and DEBUG

- The Cook Mode stays in the cook tool, because it selects the artifact form: a Debug cook writes a Debug Bundle and a Release cook writes a Bundle. Watch always cooks in Debug mode.
- The mode no longer reaches a processor. In Debug mode the cook sets the `DEBUG` global of the Asset Script to true, and in Release mode it sets it to false. The script chooses the settings: a Build Script can set `compression = not DEBUG` or select another format. The Asset Id follows from the Processor Settings that the script derives from `DEBUG`.
- Processors lose every branch on the mode.

## Inspect and validate

- Inspect and validate execute the Asset Script before they work. When the script fails, they behave as they did when a Bundle Config was wrong.

## Consequences

- `bundle.rs` keeps the runtime values of a Bundle and loses the TOML parser. The Processor Registry loses its defaults. The `Project` config root changes from `/bundles` to the Asset Script and the `build-scripts` directory, while the Output Tree, the Wave, the Read Set, the Bundle Record, the Cook Selection and the Cook Outcome stay as they are.
- Every command that needs the plan (cook, inspect, validate, watch) executes the Asset Script first.
- A Bundle Name is what `build` receives. The sweep removes the Bundle and the Debug Bundle of a name that the plan no longer declares.
- The `Bundle Config` term is retired. The Assets and Assets Pipeline glossaries hold Asset Script, Build Script, Build Map and Root Declaration.
- Watch keeps watching the project root and ignoring the Output Tree. The Asset Script is a file of the project, so Watch sees a change of it.

## Considered options

- TOML with globs and rules. It puts enumeration and derivation into the cook tool as a small bad language, and every new pattern grows the tool.
- One script per Bundle, in place of one Asset Script. Shared defaults and cross-bundle checks still need a common layer, and the map of one Bundle is a table that Lua already expresses.
- A fixed `assets.lua` with no parameter. An alternate script would be a copy, or one file that branches. The parameter lets a project hold several Asset Scripts without copying the Build Scripts.
- A sandboxed script. The script exists to scan the project and to say which files are assets, so it needs the file system.
- The debug choice inside settings, as a processor branch. Then two processors each know what Debug means, and a format choice lives in Rust instead of in the Build Script that knows the asset.
- A separate `scripting` crate. The language is one decision (ADR-0010), and the asset builder is the only consumer. `assets-pipeline` uses `mlua` directly, and a later consumer starts its own embedding when it exists.
- Both `type` and `cook` in a Root Declaration. The Processor Registry already ties one settings type to one processor and one processor to one Asset Type Id, so a second selector states one fact twice and can disagree.
- A `settings` table beside `source` and `cook`. It avoids reserved names, at the cost of one more level in every declaration. The flat table wins, and the registry keeps two field names reserved.
