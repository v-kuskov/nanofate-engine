# The Asset Script declares the Bundles of a project

We replace per-Bundle TOML Bundle Configs with one Lua Asset Script, `assets.lua` at the project root, and a `build-scripts` directory of modules that share defaults and derivations. The cook executes the Asset Script once in a fresh Lua state: it records Mounts and Bundles as data through `mount`, `build`, `Cook` and `DEBUG`, then resolves them before any write or sweep. The `bundles` directory and TOML parser are removed, because enumeration and derivation belong in a script and not in globs and rules of the cook tool.

## Consequences

- The Processor Registry holds no defaults; defaults and derivations live in Build Scripts.
- Processors no longer read the Cook Mode. The Cook Mode selects the artifact form and sets `DEBUG`, and the script chooses Processor Settings from it.
- Cook, inspect, validate and watch execute the Asset Script first.
- A Bundle Name is what `build` receives, not a path. The sweep keeps the Bundle and Debug Bundle of every declared Bundle Name and removes both forms of a name that the script no longer declares.
