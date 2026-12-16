# Build and check targets for the nanofate workspace.
#
#   make build              full build, then every verification and the format check
#   make check              every verification and the format check, no build artifacts
#   make check-all          check, then the ignored tests of the suites
#   make lint               fast check: ast-grep rule tests, then the scan
#   make test               unit tests: the #[cfg(test)] modules and the doctests
#   make test-cargo         the suites in crates/*/tests/, one binary at a time
#   make test-optional      the ignored tests of those suites; slow by design
#   make test-backend       the GPU suite; needs a Vulkan device
#   make integration-tests  every integration suite; add a new one as a dependency
#   make format             rewrite formatting with rustfmt
#   make clean              remove build artifacts
#   make hooks              make git run the versioned hooks in .githooks

CARGO ?= cargo
AST_GREP ?= ast-grep
LUACHECK ?= luacheck
STYLUA ?= stylua

.PHONY: build check check-all format clean integration-tests test-backend test-cargo test-optional hooks verify fmt-check clippy lint test

# The gate: format check, rust lints, ast-grep and luacheck, unit tests,
# integration tests.
verify: fmt-check clippy lint test test-cargo

check: verify

# Everything that runs without a Vulkan device: the gate, then the ignored
# tests of the suites. CI runs this target.
check-all: check test-optional

build: verify
	$(CARGO) build --workspace

# Every integration suite. A new suite is one more dependency on this line.
integration-tests: test-cargo test-optional test-backend

# The suites under crates/*/tests/, one binary at a time, so a failure names
# the file. A new tests/*.rs file needs no edit here.
test-cargo:
	@for f in crates/*/tests/*.rs; do \
		dir=$${f%/tests/*}; \
		name=$$(basename "$$f" .rs); \
		echo "== $$f"; \
		$(CARGO) test --manifest-path "$$dir/Cargo.toml" --test "$$name" || exit 1; \
	done

# The ignored tests of the suites, one binary at a time. A test carries #[ignore]
# when it runs longer than the one second budget of a unit test.
test-optional:
	@for f in crates/*/tests/*.rs; do \
		dir=$${f%/tests/*}; \
		name=$$(basename "$$f" .rs); \
		echo "== $$f --ignored"; \
		$(CARGO) test --manifest-path "$$dir/Cargo.toml" --test "$$name" -- --ignored || exit 1; \
	done

# The GPU suite in crates/backend-test. It needs a working Vulkan device.
test-backend:
	$(CARGO) run -p backend-test

format:
	$(CARGO) fmt --all
	$(STYLUA) .

clean:
	$(CARGO) clean

fmt-check:
	$(CARGO) fmt --all --check
	$(STYLUA) --check .

clippy:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

# The rule tests come first: a broken ast-grep rule matches nothing and
# reports a clean scan, which looks exactly like a passing gate.
# luacheck checks the Lua files for scope and shadowing; the ast-grep Lua rules
# check the syntax that luacheck does not look at. Neither checks the globals of
# a script, because a global is allowed when it is the right tool.
lint:
	$(AST_GREP) test
	$(AST_GREP) scan
	@files=$$(git ls-files '*.lua'); \
	if [ -n "$$files" ]; then $(LUACHECK) --no-global --std max --max-line-length 120 $$files; fi

# The #[cfg(test)] modules inside src/, then the doctests. Cargo rejects
# --doc in the same invocation as the other target flags, so this is two runs.
test:
	$(CARGO) test --workspace --lib --bins
	$(CARGO) test --workspace --doc

# Run this once per clone. pre-commit checks formatting and the ast-grep rules.
hooks:
	git config core.hooksPath .githooks
