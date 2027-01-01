.PHONY: help all clean test warm-test-builds build dev-test dev-build release coverage lint lint-clippy lint-whitaker typecheck fmt check-fmt markdownlint install-markdownlint spelling nixie audit rust-audit install-build-tools check-build-tools test-workflow-contracts

SHELL := bash


TARGET ?= cabochon

# Prefer the verified local linker installation for both the preflight and
# Cargo, so a system package cannot shadow the repository's pinned version.
BUILD_TOOLS_PREFIX ?= $(HOME)/.local
export PATH := $(BUILD_TOOLS_PREFIX)/bin:$(HOME)/.cargo/bin:$(HOME)/.bun/bin:$(PATH)
INSTALL_BUILD_TOOLS ?= scripts/install-build-tools.sh
CHECK_BUILD_TOOLS ?= scripts/check-build-tools.sh
CARGO ?= cargo
BUILD_JOBS ?=
RUST_FLAGS ?=
RUST_FLAGS := -D warnings $(RUST_FLAGS)
RUSTDOC_FLAGS ?=
RUSTDOC_FLAGS := --cfg docsrs -D warnings $(RUSTDOC_FLAGS)
CARGO_FLAGS ?= --workspace --all-targets --all-features
CLIPPY_FLAGS ?= $(CARGO_FLAGS) -- $(RUST_FLAGS)
TEST_FLAGS ?= $(CARGO_FLAGS)
TEST_CMD := $(if $(shell command -v cargo-nextest 2>/dev/null),nextest run,test)
COVERAGE_LINKER_FLAGS ?= -fuse-ld=lld
COVERAGE_RUST_FLAGS ?= $(RUST_FLAGS) -C link-arg=$(COVERAGE_LINKER_FLAGS)
MDLINT ?= markdownlint-cli2
BUN ?= bun
UVX ?= uvx
# `make fmt` and `make check-fmt` call mdtablefix directly. `--git` selects the
# Markdown files Git tracks and `--include-untracked` adds the untracked files
# Git does not ignore, so a new document is formatted before it is staged.
# Both modes need mdtablefix 0.6.0 or later; CI pins the version at the
# install-mdtablefix step.
MDTABLEFIX ?= mdtablefix
MDTABLEFIX_SELECT = --git --include-untracked
MDTABLEFIX_RULES = --wrap --renumber --breaks --ellipsis --fences
NIXIE ?= nixie
WHITAKER ?= whitaker

# Every uv call goes through the vendored helper, which cleans the environment,
# uses the global uv cache, runs offline first and goes online at most once. See
# https://github.com/leynos/shared-actions/tree/main/uv_gate for the contract.
# Called directly: typos-config-builder at a release tag, which the spelling
# baseline requires.
UV_GATE ?= python3 scripts/uv_gate.py
UV ?= uv
# The helper finds uv on PATH, so a caller's UV=/path/to/uv is honoured by putting
# that uv's directory first on PATH for every recipe.
export PATH := $(if $(findstring /,$(UV)),$(patsubst %/,%,$(dir $(UV))):)$(PATH)
# The CV-005 CodeScene contracts live in shared-actions and run from a full
# commit, so a fix is a pin bump. `.github/cv005.toml` holds this repository's
# only parameters.
CV005_CONTRACTS_REF ?= 88977798a5c3bae1549afb99642529488c665276
CV005_CONTRACTS = $(UV_GATE) tool --python 3.13 --from 'git+https://github.com/leynos/shared-actions@$(CV005_CONTRACTS_REF)\#subdirectory=packages/cv005-contracts' -- cv005-contracts

test-workflow-contracts: ## Check the CV-005 CodeScene workflow contracts
	$(CV005_CONTRACTS) check --repository .
# The development build standard (concordat rule `rust-build-defaults`):
# The dev profile in .cargo/config.toml leaves the backend on LLVM; the flags
# below restate the parallel frontend and target-scoped Linux `mold` linker.
# An assigned RUSTFLAGS replaces every `rustflags` table in .cargo/config.toml, so each
# recipe that sets it composes these onto any inherited value (CI's
# setup-rust exports one). Coverage, release, and Whitaker select LLVM.
BUILD_HOST_OS := $(shell uname -s)

# The resolver follows Cargo's --target precedence, stops at a Clippy `--`,
# and asks the pinned rustc for target_os. An unreadable target stops Make.
# Pass its result through `call` once; supported Ubuntu runners ship Make 4.3,
# which does not provide the newer `let` function.
TARGET_ROUTE = $(call CHECK_TARGET_ROUTE,$(shell BUILD_HOST_OS="$(BUILD_HOST_OS)" scripts/resolve-build-target.sh $(1) || printf route-error),$(1))
CHECK_TARGET_ROUTE = $(if $(filter route-error,$(1)),$(error Cannot classify Cargo target for $(2)),$(1))
NEEDS_MOULD = $(filter linux linux-clang,$(call TARGET_ROUTE,$(1)))
NEEDS_CLANG = $(filter linux-clang,$(call TARGET_ROUTE,$(1)))
STANDARD_FRONTEND_FLAG := -Zthreads=8
STANDARD_LINKER_FLAG := -Clink-arg=-fuse-ld=mold
STANDARD_RUSTFLAGS = $(STANDARD_FRONTEND_FLAG)$(if $(call NEEDS_MOULD,$(1)), $(STANDARD_LINKER_FLAG))

# Target-specific values reach the prerequisite before each compilation route.
# A test's nextest and doctest commands can select different targets.
MOULD_REQUIRED = $(call NEEDS_MOULD,)
CLANG_REQUIRED = $(call NEEDS_CLANG,)
# `strip` expands both routes, so a bad later Cargo target cannot be hidden by
# an earlier route that already needs a tool.
test: MOULD_REQUIRED = $(strip $(call NEEDS_MOULD,$(TEST_FLAGS) $(BUILD_JOBS)) $(call NEEDS_MOULD,$(BUILD_JOBS)))
test: CLANG_REQUIRED = $(strip $(call NEEDS_CLANG,$(TEST_FLAGS) $(BUILD_JOBS)) $(call NEEDS_CLANG,$(BUILD_JOBS)))
warm-test-builds: MOULD_REQUIRED = $(call NEEDS_MOULD,$(BUILD_JOBS))
warm-test-builds: CLANG_REQUIRED = $(call NEEDS_CLANG,$(BUILD_JOBS))
target/debug/$(TARGET): MOULD_REQUIRED = $(call NEEDS_MOULD,$(BUILD_JOBS))
target/debug/$(TARGET): CLANG_REQUIRED = $(call NEEDS_CLANG,$(BUILD_JOBS))
lint-clippy: MOULD_REQUIRED = $(strip $(call NEEDS_MOULD,) $(call NEEDS_MOULD,$(CLIPPY_FLAGS)))
lint-clippy: CLANG_REQUIRED = $(strip $(call NEEDS_CLANG,) $(call NEEDS_CLANG,$(CLIPPY_FLAGS)))
typecheck: MOULD_REQUIRED = $(call NEEDS_MOULD,$(CARGO_FLAGS))
typecheck: CLANG_REQUIRED = $(call NEEDS_CLANG,$(CARGO_FLAGS))

build: target/debug/$(TARGET) ## Build debug binary
dev-build: build ## Compatibility alias for the standard development build
dev-test: test ## Compatibility alias for the standard development test suite
release: target/release/$(TARGET) ## Build release binary

# Keep composite gates ordered even when the caller passes `make -j`.
all: ## Perform a comprehensive check of code
	$(MAKE) check-fmt
	$(MAKE) markdownlint
	$(MAKE) spelling
	$(MAKE) lint
	$(MAKE) test
	$(MAKE) test-workflow-contracts

install-build-tools: ## Install the pinned Rust toolchain and verified `mold` binary
	@$(INSTALL_BUILD_TOOLS)
	@$(MAKE) check-build-tools

check-build-tools: ## Verify development build prerequisites
	@CHECK_MOULD="$(if $(MOULD_REQUIRED),yes,no)" CHECK_CLANG="$(if $(CLANG_REQUIRED),yes,no)" $(CHECK_BUILD_TOOLS)

clean: ## Remove build artefacts
	$(CARGO) clean

warm-test-builds: check-build-tools ## Fetch and compile dependencies of the builds that tests start
	$(CARGO) fetch --locked
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(RUST_FLAGS) $(STANDARD_FRONTEND_FLAG)$(if $(call NEEDS_MOULD,$(BUILD_JOBS)), $(STANDARD_LINKER_FLAG))" $(CARGO) run $(BUILD_JOBS) --example warm_test_builds

test: check-build-tools warm-test-builds ## Run tests with warnings treated as errors
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(RUST_FLAGS) $(STANDARD_FRONTEND_FLAG)$(if $(call NEEDS_MOULD,$(TEST_FLAGS) $(BUILD_JOBS)), $(STANDARD_LINKER_FLAG))" $(CARGO) $(TEST_CMD) $(TEST_FLAGS) $(BUILD_JOBS)
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(RUST_FLAGS) $(STANDARD_FRONTEND_FLAG)$(if $(call NEEDS_MOULD,$(BUILD_JOBS)), $(STANDARD_LINKER_FLAG))" $(CARGO) test --doc --workspace --all-features $(BUILD_JOBS)

target/debug/$(TARGET): | check-build-tools ## Build the debug binary
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(RUST_FLAGS) $(STANDARD_FRONTEND_FLAG)$(if $(call NEEDS_MOULD,$(BUILD_JOBS)), $(STANDARD_LINKER_FLAG))" $(CARGO) build $(BUILD_JOBS) --bin $(TARGET)

target/release/$(TARGET): ## Build the release binary with LLVM and the platform linker
	cd "$(dir $(CURDIR))" && env -u CARGO_ENCODED_RUSTFLAGS -u CARGO_PROFILE_DEV_CODEGEN_BACKEND -u CARGO_PROFILE_TEST_CODEGEN_BACKEND -u CARGO_PROFILE_RELEASE_CODEGEN_BACKEND RUSTFLAGS="" CARGO_TARGET_DIR="$(CURDIR)/target" $(CARGO) +stable build $(BUILD_JOBS) --release --manifest-path "$(CURDIR)/Cargo.toml" --bin $(TARGET)

# The warm-up and the measured suite use the same non-development route.
COVERAGE_ENV = env -u CARGO_ENCODED_RUSTFLAGS \
		CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang \
		CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm \
		CARGO_PROFILE_TEST_CODEGEN_BACKEND=llvm \
		RUSTFLAGS="$(COVERAGE_RUST_FLAGS)" \
		CFLAGS="$(COVERAGE_LINKER_FLAGS)" \
		LDFLAGS="$(COVERAGE_LINKER_FLAGS)"

coverage: ## Generate lcov coverage with lld for llvm-tools compatibility
	@echo "coverage linker flags: $(COVERAGE_LINKER_FLAGS)"
	$(COVERAGE_ENV) $(CARGO) fetch --locked
	$(COVERAGE_ENV) $(CARGO) run --example warm_test_builds
	$(COVERAGE_ENV) \
		$(CARGO) llvm-cov --lcov --output-path lcov.info $(TEST_FLAGS)

lint: yamllint actionlint ## Run rustdoc, Clippy, then Whitaker sequentially
	$(MAKE) lint-clippy
	$(MAKE) lint-whitaker

lint-clippy: check-build-tools ## Run rustdoc and Clippy under the development standard
	RUSTDOCFLAGS="$(RUSTDOC_FLAGS)" RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(RUST_FLAGS) $(STANDARD_FRONTEND_FLAG)$(if $(call NEEDS_MOULD,), $(STANDARD_LINKER_FLAG))" $(CARGO) doc --workspace --no-deps
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(RUST_FLAGS) $(STANDARD_FRONTEND_FLAG)$(if $(call NEEDS_MOULD,$(CLIPPY_FLAGS)), $(STANDARD_LINKER_FLAG))" $(CARGO) clippy $(CLIPPY_FLAGS)

lint-whitaker: ## Run the installer-managed rolling Whitaker suite
	cd "$(dir $(CURDIR))" && unset CARGO_ENCODED_RUSTFLAGS CARGO_PROFILE_DEV_CODEGEN_BACKEND CARGO_PROFILE_TEST_CODEGEN_BACKEND CARGO_PROFILE_RELEASE_CODEGEN_BACKEND && RUSTFLAGS="" DYLINT_RUSTFLAGS="-D warnings" $(WHITAKER) --manifest-path "$(CURDIR)/Cargo.toml" --all -- $(CARGO_FLAGS)

typecheck: check-build-tools ## Type-check without building
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(RUST_FLAGS) $(STANDARD_FRONTEND_FLAG)$(if $(call NEEDS_MOULD,$(CARGO_FLAGS)), $(STANDARD_LINKER_FLAG))" $(CARGO) check $(CARGO_FLAGS)

fmt: ## Format Rust and Markdown sources
	$(CARGO) fmt --all
	$(MDTABLEFIX) --in-place $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)
	$(MDLINT) --fix "**/*.md"

check-fmt: ## Verify formatting
	$(CARGO) fmt --all -- --check
	$(MDTABLEFIX) --check $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)

markdownlint: ## Lint Markdown files
	$(MDLINT) '**/*.md'

install-markdownlint: ## Install the pinned Markdown linter for local Make targets
	BUN_INSTALL_BIN="$(BUILD_TOOLS_PREFIX)/bin" $(BUN) add --global --exact markdownlint-cli2@0.22.1

spelling: ## Regenerate the spelling configuration and check source and prose
	$(UVX) --python 3.14 --from "git+https://github.com/leynos/typos-config-builder.git@v0.1.3" typos-config-builder gate --scope all

nixie: ## Validate Mermaid diagrams
	$(NIXIE) --no-sandbox

audit: rust-audit ## Audit dependencies for known vulnerabilities

rust-audit: ## Audit the Rust workspace for known vulnerabilities
	set -eo pipefail; \
	manifest_list=$$(mktemp); \
	trap 'rm -f "$$manifest_list"' EXIT; \
	printf "Audit metadata phase: deriving workspace manifests\n"; \
	$(CARGO) metadata --no-deps --format-version 1 | python3 -c 'import json, sys; metadata = json.load(sys.stdin); members = set(metadata["workspace_members"]); print(metadata["workspace_root"]); [print(package["manifest_path"]) for package in metadata["packages"] if package["id"] in members]' > "$$manifest_list"; \
	workspace_root=$$(sed -n '1p' "$$manifest_list"); \
	audit_flags=(); \
	for advisory in $$CARGO_AUDIT_IGNORES; do \
		audit_flags+=(--ignore "$$advisory"); \
	done; \
	printf "Auditing Rust workspace %s\n" "$$workspace_root"; \
	sed -n '2,$$p' "$$manifest_list" | while IFS= read -r manifest; do \
		manifest_dir=$$(dirname "$$manifest"); \
		printf "Workspace Rust manifest %s\n" "$$manifest_dir/Cargo.toml"; \
	done; \
	printf "Audit execution phase: running cargo audit\n"; \
	printf "Audit failures may indicate RustSec advisories, cargo metadata errors, or documented ignores that need CARGO_AUDIT_IGNORES entries.\n"; \
	(cd "$$workspace_root" && $(CARGO) audit "$${audit_flags[@]}")

help: ## Show available targets
	@grep -E '^[a-zA-Z_-]+:.*?##' $(MAKEFILE_LIST) | \
	awk 'BEGIN {FS=":"; printf "Available targets:\n"} {printf "  %-20s %s\n", $$1, $$2}'

YAMLLINT ?= yamllint
ACTIONLINT ?= actionlint

.PHONY: yamllint actionlint

# yamllint reads `.yamllint.yml`, which extends `.yamllint-estate.yml`, and
# resolves that path against the current directory, so run it from the root.
yamllint: SHELL := bash
yamllint: .SHELLFLAGS := -eo pipefail -c
yamllint: ## Lint every tracked YAML file strictly
	git ls-files -z '*.yml' '*.yaml' | xargs -0 -r $(YAMLLINT) --strict --

actionlint: ## Lint the GitHub Actions workflows (and their shell scripts when ShellCheck is on PATH)
	$(ACTIONLINT)

.PHONY: install-kani install-verus verus kani
override PROVER_TOOLS_REF_FILE := tools/rust-prover-tools/REF
override PROVER_TOOLS_REF := $(shell awk '/^ref:/ { print $$2 }' $(PROVER_TOOLS_REF_FILE))
ifeq ($(shell printf '%s' '$(PROVER_TOOLS_REF)' | grep -Ec '^[0-9a-f]{40}$$'),0)
$(error PROVER_TOOLS_REF missing or malformed; expected "ref: <40-hex>" in $(PROVER_TOOLS_REF_FILE))
endif
override PROVER_TOOLS_SOURCE := git+https://github.com/leynos/rust-prover-tools.git@$(PROVER_TOOLS_REF)
PROVER_TOOLS_ORIGINS := $(origin PROVER_TOOLS_CONTRACT_TEST),$(origin PROVER_TOOLS)
ifeq ($(PROVER_TOOLS_ORIGINS),command line,command line)
else
override PROVER_TOOLS := $(UVX) --from "$(PROVER_TOOLS_SOURCE)" prover-tools
endif
KANI_VERSION := $(shell cat tools/kani/VERSION)
KANI_INSTALLATION ?= $(HOME)/.kani/kani-$(KANI_VERSION)
VERUS_PROOF_FILE ?= verus/lapidary_proofs.rs

install-kani: ## Install the pinned Kani release and its Z3 solver
	$(PROVER_TOOLS) z3 install --repo-root . --install-dir .verus/z3
	$(PROVER_TOOLS) kani install --repo-root .

kani: ## Run the Kani harnesses for the Lapidary kernels
	$(PROVER_TOOLS) kani check-version --repo-root .
	CABOCHON_KANI_Z3="$(CURDIR)/.verus/z3/z3" PATH="$(CURDIR)/tools/kani:$$PATH" \
		$(PROVER_TOOLS) kani exec --installation "$(KANI_INSTALLATION)" --cwd crates/cabochon-lapidary \
		--extra-arg=--package=cabochon-lapidary

install-verus: ## Install the pinned Verus release and its Z3 solver
	$(PROVER_TOOLS) verus install --repo-root .
	$(PROVER_TOOLS) z3 install --repo-root . --install-dir .verus/z3

verus: ## Run the Verus proofs
	VERUS_Z3_PATH="$(CURDIR)/.verus/z3/z3" $(PROVER_TOOLS) verus run --repo-root . --proof-file "$(VERUS_PROOF_FILE)"
