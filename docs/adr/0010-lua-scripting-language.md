# Lua 5.5 is the scripting language

We use Lua 5.5, embedded through the `mlua` crate with the `lua55` feature, as the scripting language of the workspace. Scripts for gameplay are sandboxed; scripts for build-time work are not sandboxed and have the Lua standard library and the file system.
