# Lua 5.5 is the scripting language

We use Lua 5.5, embedded through the `mlua` crate with the `lua55` feature, as the scripting language of the engine. The first use is the asset cooking configuration (ADR-0011). A declarative format cannot enumerate files, supply defaults or derive one declaration from another without growing globs, patterns and rules, and a real script does that work directly. Build-time Lua is not sandboxed: it has the standard library and the file system.

## Consequences

- The workspace takes `mlua` with the `lua55` feature.
- A script runs with the full Lua standard library and the file system. A script can read anything the process can read.
- Asset cooking is the first consumer. Runtime scripting is not part of this decision.
- Lua 5.5 is new. A move to another version changes the crate feature and the language, and it leaves the shape of the scripts.
