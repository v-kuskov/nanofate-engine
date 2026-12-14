# Lua 5.5 is the scripting language

We use Lua 5.5, embedded through the `mlua` crate with the `lua55` feature, as the scripting language of the workspace. Scripts are not sandboxed: they have the Lua standard library and the file system.

## Consequences

- The workspace takes `mlua` with the `lua55` feature.
- Runtime scripting is not part of this decision.
