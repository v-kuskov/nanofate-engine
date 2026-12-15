# Lua coding standard

## Names

- Use `snake_case` for local variables and functions.
- Use `UPPER_SNAKE_CASE` for constants.
- Use `PascalCase` for classes and factories.
- Give a module file a short lowercase name.
- Use no single-letter name except a loop counter.

## Scope and modules

- Declare a variable with `local`, near its first use.
- Define a private function with `local function name()`.
- Write nothing to the global namespace from a module unless the module is the one place that publishes a global.
- Return a table or a function from each module.
- Load a module with `require('name')` into a local named after the last part of the name.
- Validate inputs at the start of a function. Return early on a failure.

## Errors

- Return `nil` and an error value for an expected failure: `return nil, 'the reason'`.
- Call `error` or `assert` for a programming error.
- Do not drop an error that a call returns.

## Strings and layout

- Use single quotes for a constant string: an error code, a key, a setting value.
- Use double quotes for text that a person reads: an error message, a comment, a label.
- Use no semicolons. Put one statement on each line.
- Put a trailing comma after the last field of a multiline table.
- Use spaces, not tabs. Indent one level with two spaces.
- Keep a line at 120 columns or fewer.

## Banned constructs

- Do not use `goto` and do not use a label.
- Do not change the environment of a function: no `setfenv`, no `getfenv`, no assignment to `_ENV`, no `os.setenv`.
- Do not silence a finding of the linter when the finding names a real defect.

## Tools

- `make lint` runs the ast-grep rules and luacheck. Luacheck runs with `--no-global`, so it reports no global read or write; the test of a global is the review, not the gate.
- `make format` runs rustfmt and stylua.
- Assume that `stylua` and `luacheck` are installed. The project pins ast-grep, luacheck and stylua to Lua 5.4 syntax; a Lua 5.5 construct that they reject is a tool limit, not a style defect.
