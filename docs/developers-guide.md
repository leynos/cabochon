# Developer Guide

This guide explains the contributor workflow for the generated Cabochon project.

## Local Workflow

Use `make all` as the public entrypoint for non-mutating formatting checks,
Markdown linting, spelling, Rust linting, and tests. It runs these gates in
that order, including when Make receives `-j`. `make lint` runs rustdoc,
Clippy, and Whitaker. `make test` prefers `cargo nextest run` and falls back to
`cargo test` when cargo-nextest is not available. `make audit` derives the Rust
workspace root with `cargo metadata`, logs workspace member manifests, and runs
`cargo audit` once from the workspace root. `make coverage` uses
`cargo llvm-cov` with `lld`.

Cognitive complexity is not gated by Clippy. Clippy's `cognitive_complexity`
scores code after macro expansion, so it counts branching a macro generated,
and neither `Cargo.toml` nor `clippy.toml` enables it. Whitaker's experimental
`macro_aware_cognitive_complexity` gates it at `max_complexity = 9`,
CodeScene's ceiling. `dylint.toml` opts in with the `experimental` key in its
`[whitaker]` table. Fix a finding by extracting named helpers, never by raising
the threshold. A Whitaker suite installed before the lint existed (v0.2.12 or
earlier) does not register it and silently leaves the gate inactive, so rerun
`whitaker-installer` to refresh the suite after updating a checkout.

The test suite runs once per pull request, in `ci.yml`'s coverage step. That
step runs the same tests `make test` runs except the doctests, which
`build-test` runs in a step of its own with
`cargo test --doc --workspace --all-features`. The repository used to carry an
`act-validation.yml` workflow that ran `make test WITH_ACT=1`, but nothing reads
`WITH_ACT` and no test is gated on Act, so that workflow ran the whole suite a
second time and was removed. No workspace package declares features, so
`make test`'s `--all-features` selects the same tests as the coverage run's
default. `tests/workflow_suite_contract.rs` holds the split.

`.config/nextest.toml` configures a `render` test group with at most two tests
running at once. No tests are assigned to that group yet. The default profile
gives slow tests a 60-second period and terminates them after five such periods.

## Lapidary length units

`cabochon-lapidary` provides the device-independent `Emu` scene coordinate. Use
`from_emu`, `from_inches`, `from_millimetres`, `from_points` or
`from_reference_pixels` to construct one, then `to_emu` to retrieve its integer
coordinate. Each constructor checks the inclusive coordinate limit and returns
`LengthOutOfRange` when the value cannot be represented.

`Emu::parse` accepts signed decimal values with the case-sensitive suffixes
`pt`, `mm`, `in` and `px`, plus integer values with the `emu` suffix. It
rejects malformed values, fractional EMU and coordinates outside the same limit
through `LengthParseError`. Display uses the canonical `<integer>emu` form. The
integer geometry and fixed-point choices are recorded in
[ADR 0009](adrs/adr-0009-use-integer-geometry-and-fixed-point-transforms.md).

## Rust version support

The published library declares `rust-version = "1.85"` and supports stable Rust
1.85 and later. CI installs Rust 1.85.0 and checks the library with all
features and the locked dependencies from outside the checkout, avoiding the
repository's nightly-only development configuration:

```sh
cargo +1.85.0 check --lib --all-features --locked --manifest-path "$GITHUB_WORKSPACE/Cargo.toml"
```

The pinned nightly in `rust-toolchain.toml` supplies repository development
tools such as `rustfmt`, Clippy, and `rust-analyzer`; it does not set the
published library's minimum supported Rust version.

## Tooling

Run `make install-build-tools` before development builds. It installs the
toolchain and declared components from `rust-toolchain.toml` and a checksum
verified `mold` binary at the version in `tools/mold/VERSION`. Standard build,
test, lint, and typecheck targets run `make check-build-tools` before compiling
and report missing tools with an installation command. CI's pinned `setup-rust`
action installs the same `mold` version before any Linux suite job. Other jobs
may have tooling installed without selecting it as their backend.

On Linux, install `clang`, `lld`, `python3`, `uv`, and `cargo-audit` for the
full workflow. The local Markdown targets require `mdtablefix` 0.6.1 and
`markdownlint-cli2` 0.22.1; CI installs the pinned binary and uses the pinned
Markdown lint action. With `cargo-binstall` 1.22.0 available, install the
prebuilt `mdtablefix` binary through the same no-compile route as CI:

```sh
cargo binstall --no-confirm --locked --disable-strategies compile \
  --disable-telemetry --install-path "$HOME/.local/bin" mdtablefix@0.6.1
```

Check `mdtablefix --version` and put that bin directory on `PATH`. Run
`make install-markdownlint` to install `markdownlint-cli2` 0.22.1 through `bun`
into `BUILD_TOOLS_PREFIX/bin` (by default `~/.local/bin`), which Make places
first on `PATH`. `BUN` can select another compatible executable.
`make markdownlint` checks the same globs as CI, whose pinned action bundles
the same CLI version. MD010 checks code blocks; MD013 allows code-block lines
up to 120 columns.

`make spelling` runs the pinned `typos-config-builder` v0.1.3 gate over source
and prose. It regenerates `typos.toml` from the live shared dictionary and
`typos.local.toml` before checking spelling; CI runs the same target after
setting up `uv`. A successful release pin alone does not freeze the dictionary.

The repository owns `scripts/install-build-tools.sh` and
`scripts/check-build-tools.sh` solely as entrypoints for their corresponding
Make targets. `scripts/resolve-build-target.sh` is Make's private route reader:
for each Cargo invocation it gives command-line `--target` precedence over
`CARGO_BUILD_TARGET`, asks the pinned rustc for `target_os`, and refuses an
unclassifiable target. Make uses that result both for the flags it assigns and
for the linker preflight. The helper is not a general Cargo argument parser;
other local scripts should call Make targets rather than source these files. CI
provisions the same prerequisites through the pinned `setup-rust` action.
`rustup` lists the installed LLVM tools as `llvm-tools`. The preflight accounts
for the missing `-preview` suffix.

### GitHub token for tool installs

The `Install test runner` and `Install cargo-audit` steps in
`.github/workflows/ci.yml` run `cargo binstall`, which reads release metadata
from api.github.com. Each of those steps sets
`GITHUB_TOKEN: ${{ github.token }}` in its own `env:`. Anonymous requests share
a per-runner-IP rate limit, so without the token an unlucky run receives a 403,
waits, and then compiles the tool from source. Keep the token at step scope: a
job- or workflow-level `GITHUB_TOKEN` would also reach every third-party action
in the job.

### Security audit ignores

Security audit jobs may set `CARGO_AUDIT_IGNORES` for narrowly scoped RustSec
advisories that affect unused or tooling-only dependency paths. Keep each
ignore tied to a documented runtime impact analysis, and remove it when the
affected dependency leaves the graph or the project starts using the advised
runtime path.

### Release builds

`release.yml` runs on a `v*.*.*` tag push and on `workflow_dispatch`, and
builds six targets in one matrix, each leg with a `builder`.

- **Native macOS.** `x86_64-apple-darwin` builds on `macos-15-intel` and
  `aarch64-apple-darwin` on `macos-latest`, with
  `cargo +stable build --release --manifest-path <checkout>/Cargo.toml
  --target <target>`
  from the checkout's parent. `cross` has no Docker image for Apple targets;
  on a Linux runner it falls back to host cargo, which lacks the target and
  stops with E0463, so those legs could never build there.
- **Cross for the rest.** The Linux (`x86_64`, `aarch64`), Windows GNU and
  FreeBSD legs run
  `cross +stable build --release --manifest-path
  <checkout>/Cargo.toml --target <target>`
  from the checkout's parent on `ubuntu-latest`.
- **Linker for the x86_64 Linux leg.** `.cargo/config.toml` names `clang` as
  that triple's linker for the development build (with `mold`). The `cross`
  image has gcc and no clang, so the cross step sets
  `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=cc`. An environment value beats
  the configuration file and `cross` forwards `CARGO_*` variables into its
  container. The development configuration is untouched.
- **No cancellation.** `fail-fast` is off, so one failing leg cannot hide
  whether the others build.
- **Dry run.** A `workflow_dispatch` builds every leg and uploads the
  artefacts, then stops: the `release` job runs only for a tag push, or for a
  dispatch on a tag ref that sets `dry-run` to `false`. A branch dispatch
  therefore never publishes. Run the dispatch on a branch before tagging; it is
  the proof that every leg builds.

`tests/release_workflow.rs` holds these clauses: each is proved by a mutation
of a copy of the real workflow that the contract must refuse.

### Compiler cache (sccache)

The shared `setup-rust` action gives sccache a local-disk directory under
`runner.temp` on a GitHub-hosted runner. The directory is restored with
`actions/cache` on every event and saved only on a push to `main`, so a pull
request reads the cache and never writes one.

- **One shared lane.** `ci.yml`'s `build-test` and `coverage-main.yml`'s
  `coverage-upload` both set `sccache-cache-discriminator: coverage`. The
  action's default discriminator is the job ID, which would give the two jobs
  different lanes and leave the pull-request lane without a writer. Only
  `coverage-upload` runs on a push to `main`, so it is the writer and
  `build-test` is the reader. Keep the two values equal.
- **What it warms.** The lane holds the artefacts of the coverage build, so the
  coverage step of `build-test` restores from it. The lint step compiles a
  different graph and gains almost nothing from it; measured on frankie, lint
  hit 2.5 % and the coverage step hit 100 %.
- **`expect-cache: any`.** A GitHub-hosted job accepts whichever cache backend
  the runner offers, so the input is set explicitly.
- **`release.yml` disables it.** The release job builds with `cross` inside a
  container that receives neither `RUSTC_WRAPPER` nor `SCCACHE_PATH`, so
  sccache is switched off there with `use-sccache: 'false'`. The contract
  `tests/sccache_lane.rs` holds all three clauses (`expect-cache`, the shared
  discriminator, and the release switch) by action name and inputs, never by a
  revision.

## The build standard

Bare Cargo development commands, the public `make build`, `make test`, and
`make typecheck` targets, and the rustdoc and Clippy phases of `make lint` use
LLVM (the default backend) and the parallel `rustc` frontend (`-Zthreads=8`).
On Linux, these development routes also use the `mold` linker
(`-Clink-arg=-fuse-ld=mold`). `.cargo/config.toml` supplies the dev-profile
backend and flags when Cargo runs from this checkout; Make restates the flags
because its recipes assign `RUSTFLAGS`. On x86_64 GNU/Linux, the configured
linker launcher checks that `ld.mold` on the selected `mold` binary's `PATH`
directory is the same pinned executable, then gives that directory to `clang`
with `-B`. This prevents Clang from silently choosing an older system
`ld.mold`. The local binary installer and CI's `setup-rust` action both add
their verified binary directory to `PATH`. `mold` is Linux-only; other
platforms keep their platform linker. Install the pinned `mold` binary and keep
it on `PATH` before running Linux development targets. Cargo selects one
`rustflags` source rather than merging them, so every source repeats the
frontend flag.

The public `make dev-build` and `make dev-test` targets remain compatibility
aliases for `make build` and `make test`, so they inherit the same development
flags.

An assigned `RUSTFLAGS` replaces the configuration's flags, so Make restates
the frontend and linker flags alongside warnings policy and any inherited
flags. It selects `mold` only for a Linux compilation target on a supported
Linux host, including when a Make caller uses `CARGO_BUILD_TARGET` or Cargo's
`--target` flag. The test, rustdoc, and Clippy invocations are evaluated
separately. Coverage explicitly selects LLVM for both dev and test profiles,
sets instrumentation flags without adding the development frontend or `mold`
linker flag, and uses `lld`. The local coverage and Whitaker routes remove
inherited `CARGO_ENCODED_RUSTFLAGS`, which would otherwise take precedence over
`RUSTFLAGS`. Both hosted coverage lanes fail before measurement if that encoded
variable is present; their explicit profile settings select LLVM. The pinned
coverage action then owns its instrumentation flags. The release Make target
clears `RUSTFLAGS`, invokes Cargo from outside the checkout with an absolute
manifest path, and fixes `CARGO_TARGET_DIR` to the checkout's `target/`
directory. The release recipe does not add the development frontend or linker
flags; this selects the LLVM release profile without loading development
configuration while keeping packaged output at its expected path. It selects
stable Cargo and removes inherited encoded flags and backend profile overrides;
CI's stable native and `cross` routes make the same exclusions. A direct nightly
`cargo build --release` from the repository root still gets the configured
frontend and Linux linker unless its caller excludes them. Use the documented
parent-directory and absolute-manifest route for stable release builds, which
keeps working if a Cranelift opt-in restores the nightly-only profile key that
stable Cargo rejects. Whitaker runs from the checkout's parent with an absolute
manifest path under its installer-managed toolchain. It removes inherited
backend profile overrides and encoded Rust flags. The temporary driver no
longer inherits unstable profile settings, and the repository check starts
outside `.cargo/config.toml` discovery. Its own `DYLINT_RUSTFLAGS=-D warnings`
promotes suite findings to errors, so the lint gate fails when a rolling lint
reports a warning.

The diagram summarizes route-specific Rust flags and linkers. Bare Cargo reads
the checkout configuration. Make's public `build`/`dev-build`, `test`/
`dev-test`, `lint-clippy`, and `typecheck` targets compose inherited
`RUSTFLAGS`, `RUST_FLAGS`, and target-scoped flags. Each recipe names the two
fast flags directly, as `STANDARD_FRONTEND_FLAG` (`-Zthreads=8`) and, when the
target needs `mold`, `STANDARD_LINKER_FLAG` (`-Clink-arg=-fuse-ld=mold`) behind
the `NEEDS_MOULD` condition for the arguments that recipe passes to Cargo. The
Concordat build-defaults rule reads variable references but cannot follow a
user-defined function, so the recipes no longer go through
`$(call STANDARD_RUSTFLAGS,...)`; that helper stays, with the same expansion,
for any caller. Supported Linux targets use `mold`, and non-Linux targets use
their platform linker. Coverage uses LLVM with `clang` and `lld`; release
clears Rust flags and runs stable Cargo outside config discovery.

```mermaid
flowchart TD
    start["Build, test, lint, or release command"] --> route{"Execution route?"}
    route -->|"Bare Cargo"| config[".cargo/config.toml defaults<br/>LLVM; -Zthreads=8<br/>Linux cfg adds mold"]
    route -->|"Public Make dev targets"| compose["Inherited RUSTFLAGS<br/>+ RUST_FLAGS (-D warnings)<br/>+ named fast flags"]
    compose --> target{"Compilation target"}
    target -->|"Supported Linux target"| mold["-Zthreads=8<br/>+ mold linker flag"]
    target -->|"Non-Linux target"| platform["-Zthreads=8<br/>+ platform linker"]
    route -->|"Coverage"| cov["LLVM profiles<br/>COVERAGE_RUST_FLAGS<br/>clang + lld; no -Zthreads=8 or mold"]
    route -->|"Release"| stable["Stable Cargo outside config discovery<br/>RUSTFLAGS cleared; platform linker"]
```

_Figure 1: Rust flags and linker selection by build route._

`tests/build_standard_contract.rs` checks the configured flags and evaluated
Make commands on Linux and macOS. `tests/build_backend_contract.rs` checks the
LLVM default and the coverage, Whitaker, and release exclusions. CI installs
the linker through `setup-rust` before running the suite, including the
coverage action's indirect test route.

### Builds that tests start

`tests/public_api_contract.rs` starts its own rustdoc builds. `make test`,
`make coverage` and both CI coverage jobs first run `make warm-test-builds` or
the same program, so the timed suite never compiles a dependency for them. Both
Make targets first run `cargo fetch --locked`, because the nested builds work
offline and need crates that the root package does not use. The test and
`examples/warm_test_builds.rs` share `tests/support/nested_builds.rs`, which
fixes the target directory, flags and offline mode.

The Enfilade token checks in `crates/cabochon-enfilade/tests/compile.rs` start
builds through `trybuild`, which takes its flags and output directory from the
environment. The test therefore runs its cases in a child process with the
settings in `tests/support/nested_settings.rs`, which the other nested builds
share. The warm-up program starts the same child, and the test fails if a
dependency still needs compiling.

To add a test that starts a build with dependencies, put the build in that
module and call it from the warm-up program. Before running the public API test
directly with Cargo, run `make warm-test-builds`. The test reads Cargo's report
and fails with that instruction if any dependency was compiled. The module
fixes every setting that enters Cargo's fingerprint, because `cargo llvm-cov`
moves the build directory and the CI coverage action removes the backend
selection. Do not rely on matching environments between workflow steps. The
lint policy probe needs no warm-up, because it has no dependencies.

### Cranelift

The development builds use LLVM. Experiments showed no benefit from Cranelift
for Cabochon. The toolchain manifest, installer, build preflight and Whitaker
CI require no Cranelift component. See the
[estate ADR](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md).

A local experiment requires installing the component separately. Enabling the
commented `[profile.dev]` selection changes the build contract checked by
`tests/build_backend_contract.rs`. An inherited
`CARGO_PROFILE_DEV_CODEGEN_BACKEND` can also override the default. The
`[unstable] codegen-backend` key remains in `.cargo/config.toml`. Stable Cargo
rejects the nightly-only profile key even for a release-profile build, so an
opt-in that restores the key makes it refuse the repository root; with the
selection disabled the repository does not assert either outcome there. The
release workflow therefore keeps running stable Cargo or `cross` from the
checkout's parent directory with `--manifest-path` pointing into the checkout:
Cargo discovers configuration from its working directory, yet still builds this
manifest. Its empty `RUSTFLAGS` keeps the development frontend and linker out.
`tests/stable_cargo_config.rs` builds the real release binary from the parent
working directory with the absolute manifest path. The full suite must pass
under the default backend on the integrated head.

## Coverage publication

Coverage has two workflows, and the split is a contract (concordat's CV-005,
`main-owned-codescene-coverage`), not a convention.
[ADR 0006](adrs/adr-0006-main-owns-coverage-publication.md) records the
decision. The `codescene` environment exists. GitHub read-back confirms its
deployment allow-list permits only `main` and administrator bypass is enabled.
Secret placement in that environment and removal from repository-level secrets
remain unverified: GitHub returned HTTP 403 for secret-name listings. Publisher
run [38128492817](https://github.com/leynos/cabochon/actions/runs/38128492817)
succeeded for coverage generation, ratchet-baseline saving, and CodeScene
upload; it does not establish the token's storage location.

- `ci.yml` measures lld-linked lcov coverage on every pull request with the
  shared `generate-coverage` action, `with-ratchet: 'true'` and
  `publish-artefact: 'false'`. A drop against the ratchet baseline fails the
  pull request. The lane holds no CodeScene credential, has no upload step, and
  never contacts CodeScene.
- `coverage-main.yml` runs on every push to `main` and on dispatch. It measures
  the same source with the same action, format, output path, and default
  baseline files. A push to `main` writes the ratchet baseline every pull
  request compares against; a dispatch reads it without advancing it. The lane
  then uploads the report to CodeScene in explicit upload mode. A check step
  reports whether the secret is set by evaluating
  `${{ secrets.CS_ACCESS_TOKEN != '' }}` into its output, and no step holds the
  token in its `env`, because the composite upload action would hand a step
  `env` to its nested `upload-artifact` and cache steps; the upload step passes
  the secret as its `access-token` input. The check runs earlier in the
  upload's own job, under no default shell, since a step's output is readable
  only there. The upload's `if:` is exactly
  `steps.codescene-token.outputs.available == 'true'` joined by `&&` to
  `github.ref == 'refs/heads/main'` (a dispatch can name any branch, and any
  further conjunct could only narrow, defeat, or invert the upload), and the
  workflow's concurrency group, exactly
  `${{ github.workflow }}-${{ github.ref }}` at every level, never cancels a
  run in progress and never overlaps two runs, so triggered runs (push and
  dispatch) upload in commit order and a burst of merges cannot abandon a
  baseline write. A manual re-run of an older `main` run is an operator action
  that republishes that commit's coverage and baseline until the next push
  supersedes it. The workflow answers exactly a push to `main` and
  `workflow_dispatch`, and the coverage selection both lanes run is pinned in
  the contract.

The selected coverage action saves the persistent ratchet baseline only on a
push to `main`. A permitted manual dispatch on `main` can upload coverage
without advancing that baseline; the next push updates it. There is no
`schedule` trigger.

The reasons are both quiet failures: a pull request from a fork cannot read the
secret, so an upload there is silently skipped, and CodeScene accepts an upload
only for a branch it analyses, which a pull request head is not.

The integration test `tests/cli_greeting.rs` launches the generated `cabochon`
executable and checks its greeting. The coverage jobs build all targets, so the
spawned binary inherits the profiling environment and contributes coverage for
the application path exercised by the test. The ratchet compares that report
with the configured baseline; the earlier zero-coverage rationale no longer
applies.

`make test-workflow-contracts` enforces the split by running
`cv005-contracts check`, the shared contract library in `leynos/shared-actions`
(`packages/cv005-contracts`), from a full commit named by `CV005_CONTRACTS_REF`
in the Makefile; CI runs it in a "Check the CV-005 contracts" step. A fix to
the rules is therefore a pin bump. The target needs `uv`, which fetches the
Python 3.13 the library runs under. The repository's parameters are in
`.github/cv005.toml`: its `repository` name and the `[selection]` the baseline
measures, which the publisher's generator must carry and every pull-request
lane must match. The library's own suite proves each rule refuses the shape it
exists to refuse, so this repository keeps no copy of the readers or the
refusal cases.

The rule covers every workflow a pull request can reach, following local
reusable-workflow calls transitively, and every other workflow too: only the
publisher may hold the token, reach a secret by a computed name, name the
CodeScene host, run the CLI or the uploader, or touch the retired
`CODESCENE_CLI_SHA256` variable. Workflows are read strictly: a duplicate key,
or a workflow declaring both `on` and `true`, is refused rather than silently
resolved, and a reading failure exits 2 rather than passing. The pull-request
surface is seeded by every event that runs a workflow for a pull request, and a
workflow a push starts, or one it calls, may run a ratcheted coverage step only
behind `if: github.event_name == 'pull_request'`, so the publisher stays the
baseline's only writer. When adding a workflow, keep CodeScene, `cs-coverage`,
and the token out of it unless it is the publisher; the library names the
clause a change breaks.

## Workspace and proof tools

The root package retains its greeting and Rust 1.85 minimum. Members under
`crates/` inherit the workspace lint tables. Keep the geometry crate
independent of the runtime. Share fixtures through integration tests only. The
integration checks under `tests/` share the locked Cargo metadata reader in
`tests/architecture/rules.rs`. They compare direct production and build edges
by package name, verify lint inheritance and check feature declarations. Only
policy tests may consume the reader. The lint probes compile isolated positive
and negative controls with the same Clippy policy. Use the workspace’s
`googletest` matchers for installer output in the root integration tests.
Propagate assertion failures alongside fixture errors so the failing command
and unexpected output remain visible.

Run `make install-kani` and `make install-verus` to provision the versions under
`tools/` with the revision in `tools/rust-prover-tools/REF`. Run `make kani`
for Lapidary harnesses and `make verus` to prove the production kernels. These
checks run separately from development builds. Kani uses its own nightly and
model checker. Both installers provision the pinned Z3 solver. The Kani recipe
prepends `tools/kani` to the child process search path. Its `z3` launcher
selects `smt.bv.solver=2` for signed bit-vector proofs and forwards all solver
arguments to the pinned binary via `CABOCHON_KANI_Z3`. Verus uses its release
toolchain and an explicit solver path. Neither check establishes host linker or
rendering behaviour.

## Lint baseline

The root manifest's `[workspace.lints]` tables apply the Concordat Rust
baseline at revision `902d034d9da8e7ca33a0d4032770519dd1609de2` with
`missing_docs_in_private_items = "deny"`. Each package inherits them through
`[lints]` with `workspace = true`.

- Fix violations at source. Reserve a reasoned `#[expect]` for a proven
  macro-expansion artefact or genuine floating-point arithmetic; never use
  `#[allow]` or an expectation as a source-fix backlog.
- `clippy.toml` carries the companion thresholds (argument count, function
  length, nesting) and the `disallowed-methods` list that bans direct
  `std::env` access. Reach for an injected environment reader instead of
  `std::env::var`/`var_os`/`vars`/`set_var`/`remove_var`, and pass a directory
  in (or use `Command::current_dir` for a child process) instead of
  `std::env::set_current_dir`, which changes the whole process's working
  directory.
- The pinned nightly toolchain in `rust-toolchain.toml` supplies `rustfmt`,
  `clippy`, and `rust-analyzer`, so `make lint`'s Clippy and rustdoc checks and
  editor tooling all run consistently for every contributor.

## CI linker provisioning

CI also installs `clang` and `lld` through `setup-rust`'s `install-clang-lld`
input, which installs both on Linux and fails the job unless `clang` and
`ld.lld` resolve on `PATH`; the workflows carry no hand-rolled `apt-get` step.
Both inputs skip with a notice on other platforms and set no linker flag, so
`.cargo/config.toml` and the coverage step's environment still choose which
linker runs. `tests/linker_provisioning_contract.rs` reads the parsed
`setup-rust` step of each CI workflow and asserts both inputs are `'true'` and
that no step installs a linker by hand.

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the concordat canon; do not edit
it). The base ignores Helm chart templates (`**/charts/**/templates/`), so a
tracked file there is passed to yamllint but not checked, and a local `ignore`
in `.yamllint.yml` replaces that entry rather than adding to it. Run it from
the repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their Bash
and `sh` `run:` scripts when it is on `PATH` (it skips PowerShell steps).

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.

## Constructing a Lapidary scene

Start with `cabochon_lapidary::scene::Scene::blank` and a non-empty media
rectangle. Allocate a distinct node identifier for each child, including groups
and placements. The default layer and root both use zero in separate
namespaces. Call `Scene::validate` after editing and before exchange or
resolution. A shared child can reuse its parent's identifiers. All placements
contribute to the
[expansion limits](cabochon-design.md#83-lapidary-virtual-device-interface).

### Keeping checked types sealed

`Emu`, `Rect`, `Fixed16`, `Scale120`, `DevicePoint` and `ResolvedScene` keep
their fields private, so other crates must use the checked constructors.
`crates/cabochon-lapidary/src/sealed_contract.rs` holds a `compile_fail`
doctest for each tuple type and for each private field of the others. The
doctests build as separate crates and need no nested Cargo build, so they
replace `trybuild` here. Add a case with its exact error code for each new
private field that a guarantee relies on.

### Exchanging a scene

Use `cabochon_lapidary::SceneDocument` as the sole interchange API.
`SceneDocument::encode` validates the source. `SceneDocument::decode` checks
the version before decoding the page and validates the expanded tree and
references before returning a `Scene`.

Keep Serde derives and base64 conversions in the private `document::wire`
records. Keep JSON parsing and writing inside `document`. Add fields to the
wire records and convert them at this boundary. Leave domain types free of
Serde derives. Check the [version 1 format](lapidary-scene-document-v1.md) and
the [design](cabochon-design.md#83-lapidary-virtual-device-interface) before
extending the format.

## Mapping a scene

Use `DeviceMapping::scene_to_device` for exact display positions and
`device_to_scene` for input. Use `snap_out` to obtain half-open device
coverage. Apply `PixelRect::dilated_by_one` once when antialiasing requires a
margin. Submit points to the renderer through `to_backend_units` on a display or
`PageMapping::to_page_units` for page output. Propagate `GeometryOutOfRange`
if conversion fails. The
[design](cabochon-design.md#83-lapidary-virtual-device-interface) defines the
rounding and precision limits.

## Exercising text geometry

Lapidary owns the
[`TextLayout` port](cabochon-design.md#83-lapidary-virtual-device-interface).
Supply one adapter per resolution. A Burin adapter implements `layout` to
position glyphs and caret stops in physical coordinates relative to the
baseline. Each glyph names its face with a `FontKey` and its source cluster
with a UTF-8 byte offset. Implement `font_data` to return the same bytes and
collection index throughout that resolution.

Call `ShapedRun::retain_fonts` with the original text and the shared `FontSet`.
It checks offsets and retains each used face once. Discard the partial scene
and font set on failure.

### Testing without a font engine

Use `MonospaceTextLayout` from the substrate test kit in integration tests.
Each extended grapheme advances one em. Runs above 65,536 cells fail before
allocating another glyph. The adapter uses `unicode-segmentation` and reverses
whole cells in right-to-left runs. Its synthetic face has no renderable font
outlines. Run `cargo test -p cabochon-substrate-testkit --test text` for the
geometry and failure cases.

## Resolving a retained scene

Pass a validated source and a layout service to `cabochon_lapidary::resolve`.
An error discards the partial output. Use `items()` in back-to-front order,
using each item's transform and full clip. The outer page selects printable
layers for print and visible layers otherwise. Embedded pages introduce a fresh
namespace and another clip. Glyph and hit vertex budgets each allow 262,144
entries across all instances.

The resolver uses `Transform::clip_corner` only for retained clip rectangles.
Each source axis contributes a directed interval to each output coordinate.
Round its lower endpoint down and its upper endpoint up before adding the
contributions. This preserves a half-unit strip under an integral shear without
replacing the polygon by a bounding box. Paint and hit testing share these
corners. Ordinary path vertices still use `Transform::apply`.

Use `hit_test` for delivery and `hit_test_all` for front-to-back selection.
Accessibility nodes use the same item extents. `damage` compares equal paint
prefixes and disjoint suffixes and includes both changed middles. Snap each
region outwards and add the explicit antialiasing margin at the device. Run
`cargo test -p cabochon-substrate-testkit --test resolution` for examples.

## Formal verification scope

The [formal workflow](../.github/workflows/formal.yml) runs on manual dispatch
and Mondays at 04:17 UTC. It installs the pinned tools and runs `make kani` and
`make verus` with a one-hour job timeout. It uses the development linker for
build scripts. The verification toolchains control the checked code.

- Kani checks each unit constructor over every `i64`, the fixed-point floor over
  every coefficient and length, and the renderer cutoff. Every cover property
  must be satisfied. Kani shares no specification with Verus, so it also acts
  as a cross-check on the quantization kernel.
- Verus verifies the production kernels in
  `crates/cabochon-lapidary/src/kernel`.
  [The proof entry point](../verus/lapidary_proofs.rs) includes those files by
  path. Cargo compiles the same files, because `verus!` erases specifications.
  No second copy exists to drift.

### Working on a verified kernel

Put a function in `kernel` only if its correctness must hold for inputs of any
size and it needs nothing beyond `vstd` and other kernels. Callers outside the
module must not repeat its arithmetic. Keep public documentation, error types
and conversions in the owning domain module, such as `geometry` or `mapping`.

- State what a caller may rely on in `ensures`. Avoid `requires` on a function
  that code outside the kernel calls, because Cargo does not check it.
- Prefer a type invariant, as `Emu` and `Rect` have, to a repeated range
  condition.
- Access slices with `get` and use checked Euclidean division. Clippy applies to
  the erased code, and `vstd` specifies those forms.
- Import names used only by specifications under `#[cfg(verus_keep_ghost)]`.
- Run `make verus`, then the ordinary gates. To check a specification, break the
  code deliberately and confirm that the proof fails.

`vstd` must match `tools/verus/VERSION` exactly. Update both together.
`tests/verus_mirror_contract.rs` checks that match, the kernel inventory, the
shared source path and a contract in each kernel. It also rejects functions
outside `verus!` and trusted proof shortcuts such as `assume` and
`external_body`.

### Proof inventory

| Kernel      | Proved                                                          | Not covered                                                  |
| ----------- | --------------------------------------------------------------- | ------------------------------------------------------------ |
| `lattice`   | Coordinate range, non-empty rectangles, membership              | Unit scaling, which Kani checks                              |
| `decimal`   | Grammar, exact values and one verdict for text of any length    | Conversion of faults to public errors                        |
| `transform` | Exact floor and bounds that enclose every exact image           | Composition, clip corners, continuous ink bounds             |
| `winding`   | Signed half-open crossings, prefilter, rectangle agreement      | Curve flattening                                             |
| `hit`       | Clip conjunction, fill rules and the greatest covering index    | Construction of regions, `hit_test_all`                      |
| `damage`    | Equal paint order outside the listed extents                    | That resolved extents contain all ink, global output changes |
| `device`    | Exact projection and edges, coverage with margin, floored units | Inverse mapping and Burin's conversion to floating point     |

The damage theorem has two premises that its caller supplies. Equal operations
must look alike, which holds because `ResolvedItem` derives equality over every
painting input. Ink must stay inside its extent, which the generated resolution
suite checks for paths, images and text boxes. The generated damage suite also
decides from independent ink which operations mark a point. The trusted base is
Verus, Kani, their solvers, the Rust compiler and the `vstd` specifications of
standard library functions.

### Generated suites

`cargo test -p cabochon-substrate-testkit --test generated` compares the public
API with an independent recursive interpretation of each scene. The suites use
a fixed seed and 256 cases. Each names the classes of case it must reach and
fails if the generator reaches too few, for example fewer than 20% with
overlapping hit regions. Set `PROPTEST_CASES` for a deeper run. When a new kind
of content is added, extend `generated/scene.rs`, `generated/oracle.rs` and the
class lists together.

A failure adds its seed to `proptest-regressions/generated.txt` in the testkit
crate. Commit that file with the repair. Every suite replays all saved seeds
before its own cases, and one test checks the saving and replay.

## Checking adapter and public type boundaries

The [import test](../tests/architecture_import_contract.rs) reads the workspace
through a directory capability and parses Rust modules with `syn`. Cargo
metadata maps aliases to package names. Lapidary can name Serde, JSON and
base64 only under `document`. Paths in macro token streams and derive arguments
are outside this check. The package dependency test checks every
non-development edge separately.

Both tests read [one ownership table](../tests/architecture/ownership.rs). To
admit a dependency, add one row with the package name and the modules that may
import it, as paths below `src` such as `backend/vello`. A listed module covers
everything beneath it. An empty module list allows every module. Add a row for
a new workspace member as well. Packages whose names contain `enfilade`,
`runtime` or `portal` stay forbidden to substrate members even if a row lists
them. A new member counts as substrate until `ABOVE_SUBSTRATE` in the same file
names it, and its row must still list each such package.

The [public interface test](../tests/public_api_contract.rs) uses
`rustdoc-json` with the repository nightly and `public-api` to inspect
qualified type paths, including aliases. It allows Lapidary and the standard
library. The fixture must expose two deliberate serialization leaks. The child
build uses [its own output directory](#builds-that-tests-start) with
instrumentation flags cleared and offline Cargo resolution. Nextest runs one
such check at a time. On a clean machine, let Cargo fetch the locked workspace
dependencies before running the tests offline.

## Publishing semantic history

Use `cabochon_enfilade::Token` for byte-preserving conversion of object and
revision identifiers. The shared implementation uses `the_newtype::Newtype` for
the two validated wrappers. `nutype` restricts provider keys to 1–96 ASCII
letters, digits, dots, hyphens and underscores. Allocate tokens outside the
graph. Keep the history private to the coordinator and submit the complete set
of changes to `History::publish` in one call. A successful call advances
in-memory heads together. Durability requires a separate storage commit.

Run `cargo test -p cabochon-enfilade` to exercise token conversion, stale draft
rejection, undo, restoration and opaque content preservation.

Run `make warm-test-builds`, then
`cargo test -p cabochon-enfilade --test compile`, to check the token types with
`trybuild`. Review the diagnostics before updating fixtures. A missing import
or a dependency error cannot establish that two token types remain distinct.

## Registering and invoking selectors

Contribute a static `Registration` with `inventory::submit!`. The runtime
indexes provider and selector names after checking them against the same
bounded key grammar as Enfilade. Treat the broker as session-private. Its
`bind`, `issue`, `begin` and `finish` operations belong on trusted host and
coordinator paths. Retire transaction identifiers after use. A session retains
the retired identifiers until shutdown to prevent accidental reactivation.

Pass a `monotony` clock to the broker. Use `StdMonotonicClock` at the
composition root and `SharedManualMonotonicClock` in deterministic tests. Keep
the subject and transaction types distinct with separate `newt-hype` bases.
`Broker::dispatch` fills a caller-owned audit slot on success and denial.
Consume it before reusing the slot. Discovery and dispatch emit `tracing` spans
without request arguments. The session service owns subscriber installation. Run
`cargo test -p cabochon-runtime` for examples.

## Checking transaction recovery

Run `cargo test -p cabochon-runtime --test recovery` to explore the
[ADR 0015](adrs/adr-0015-publish-one-transaction-decision.md) reference model
with Stateright. The negative controls must still find mixed generations. The
restart scenario exercises idempotent cleanup. Keep adapter fault injection
separate from the model so both sides of the storage contract remain
independently testable.

## Checking editable providers

Add `cabochon-provider-testkit` as a development dependency. Implement `Driver`
against the public provider interface in an integration test. Seed one
disposable object, two distinct values and a non-empty future field. Derive the
expected descriptor from the contract independently of discovery. Count handler
entries even when a call returns an error.

Call `verify` with the driver and fixture. Interrupt before the decision and
after commit before installation. Reopen the same backing data on every
restart. The [reference adapter](../crates/cabochon-runtime/tests/provider.rs)
retains an in-memory journal across broker replacement. Durable adapters need
process interruption tests as well. Run
`cargo test -p cabochon-runtime --test provider` to check the reference adapter
and negative controls.

## Comparing currency declarations

Run `cargo test -p cabochon-runtime --test authoring` for the
[currency exercise](currency-contract-v1.md). The integration test uses Logos
and Chumsky on static declarations of up to 4096 bytes, `hex` for the shared
identity tokens and Serde JSON to reopen placement records. Authoring
dependencies stay in the runtime's development dependencies. The behavioural
case rebinds a Rust object twice, preserving its document placement.

## Burin text fixtures

The data crate carries five regular faces from
[Google Fonts](https://github.com/google/fonts/tree/main/ofl). Each directory
contains its upstream Open Font Licence with trailing spaces trimmed. Run
`sha256sum -c SHA256SUMS` inside `crates/cabochon-fonts` after checkout. The
subsets cover examples only. They are unsuitable as desktop defaults.

The inputs are the variable TrueType files in `notosans`, `notosansarabic`,
`notosanshebrew`, `notosanssc` and `notosanscanadianaboriginal`. FontTools
4.69.1 instantiated weight 400 and width 100 where available. Subsetting
retained all layout features and name IDs. Latin covers U+0020–007E,
U+00A0–00FF, U+0300–036F, U+2000–206F, U+20AC and U+FFFD. Arabic and Hebrew
cover their respective Unicode blocks, space and U+200C–200F. Simplified
Chinese includes space and `你好世界`. Fluent pseudo-locales additionally use
the character maps from `fluent-pseudo` 0.3.3. Latin supplies the mapped
letters where available, Simplified Chinese supplies U+2200, U+2229 and U+22A5,
and Canadian Aboriginal supplies U+15E1. When updating fonts, review coverage
and licences before renewing the hashes.

### Shaping a text run

Register the static faces in fallback order with `ParleyTextLayout::new`.
Supply one regular, non-variable face per family. A session accepts 1–256 faces
and maps each zero-based registration index to a Lapidary font key. Each
request describes one line with a positive em size and language tag. System
font discovery is disabled. A missing script returns `NoFontCovers`. The four
bundled subsets deliberately omit emoji.

Parley shapes at 1,024 units per em. The private `float_boundary` module
accumulates advances in double precision and rounds physical positions to
nearest with ties to even. It rejects non-finite and out-of-domain results.
Glyph extents include one physical unit of rounding margin. Raster and vector
playback must retain the selected font and the baseline-relative positions from
the resolved scene.

### Raster workstations

Resolve a page with the registered layout adapter. Supply a `RasterRequest`
containing a device mapping and non-zero viewport dimensions to
`RasterWorkstation`. Pass the longest permitted edge, in pixels, to
`ThumbnailWorkstation`. It selects the largest representable scale in steps of
1/120 that fits the whole page. A page that cannot fit at the smallest step
fails explicitly.

The software backend allows 4,194,304 destination pixels and a separate
4,194,304 decoded image pixels per frame. Each image placement consumes its
decoded area. A failed decode includes the placement path in the typed error.
Keep that path out of telemetry. Run the output contract with
`cargo test -p cabochon-burin --test output`.

### Interactive redraw

Create an `InteractiveSurface` with the viewport dimensions. Supply a snapshot,
extra exposure damage, and the device mapping to `redraw`. The first frame and
any remapping replace the complete buffer. A stationary viewport adds the
computed edit damage even when the host supplies no exposure events. Each
changed rectangle is rounded outwards and dilated by one pixel. The frame
report lists actual row-major writes into the premultiplied RGBA buffer. Pixel
words use native byte order.

The backend clips playback into a full-sized temporary frame. Only reported
spans reach the committed buffer. Per update, the surface accepts up to 65,536
clipped rectangles, 262,144 projected row spans before merging and 33,554,432
pixels of aggregate rectangle area. The caller can retry a failed update on a
fresh surface. Failed renders preserve the old frame.

### Semantic projections

The accessibility, hit map and clipboard geometry adapters emit JSON version 1.
The `units` field is `emu`. Rectangles contain the minimum and exclusive
maximum corner in that order. The `contents` field holds the accessible tree,
ordered hit records or media rectangle respectively. Each JSON buffer accepts
up to 16 MiB through `bytebudget`.

The pick buffer samples integer device positions in row-major order. Zero
denotes background. Other values index the ordered hit records from one. These
positions are transient and differ from a document's own region identifiers.
The pick budget allows 67,108,864 vertex and clip operations across the
viewport. Clipboard preparation returns the exact geometry and PNG together and
leaves host publication to the caller.

### Observing Burin output

The application installs its recorder and tracing subscriber and calls
`cabochon_burin::describe_render_metrics()` before the first preview. Each
workstation opens a synchronous `burin.render` span. The host can collect
`burin_render_total` by workstation and outcome, `burin_render_failures_total`
by workstation and class, and `burin_render_seconds` by workstation. Only the
private observation module translates enum variants to labels and measures
elapsed time with Monotony. Keep identifiers in the separate diagnostic scene.
The output tests exercise both paths with a thread-local debugging recorder.

### PDF read-back tests

The testkit requires Rust 1.92 for Krilla and Hayro Interpret.

Run `cargo test -p cabochon-substrate-testkit --test pdf`. The integration test
owns a Hayro recording device for single-page fixtures. It records page-space
points with the origin at the top left. A handwritten fixture checks the reader
independently of the writer. Preserve its cross-reference offsets and line
endings. The Krilla probe uses glyph indices from the checked-in font subsets.
Recheck the indices when updating fonts. Keep both libraries behind test
boundaries in this crate.

### Vector playback

Burin and its testkit require Rust 1.92. Only the private Krilla backend
translates scene coordinates, annotations and font keys into PDF types. It uses
the shared image budget and the resolved glyphs. A document owns its font
index, marked content identifiers and decoded pixel allowance. Discard the
complete job on failure. Printer selection and spooling belong to a host.

### Check application declarations

Run `cargo test -p cabochon-escutcheon` on the pinned nightly. The KDL 2 parser
requires Rust 1.95. It uses source spans with its default serialization feature
disabled. The `ResourceSource` adapters accept at most 256 entries per listing
and 256 KiB per file. Use portable relative paths up to 256 bytes. A manifest
permits at most 128 opening braces and 32 block comment openers, including
those inside strings, before parsing. A layout has at most 16 levels. The
compiler reports at most 128 structural issues with one-based lines and
columns. The reserved commands are `dialog.ok`, `dialog.cancel` and
`window.close`. Resolve shortcuts at application scope. Pass the fallback chord
from the same physical event when the active keyboard layout requires it.

The checker and host share `cabochon_escutcheon::compile`. The compiler accepts
at most 32 installed locales, 16 preferences and 64 icons. The SVG reader
limits the XML tree to 1,024 nodes and the viewport to 4,096 pixels per axis.
Only the icon adapter converts those coordinates to EMU. The manifest reader
also limits slash-dash comments to 32 openers. After installing a recorder, call
`describe_compile_metrics()` and collect `escutcheon_compile_total` by
outcome. The `escutcheon.compile` span covers the full attempt. The telemetry
integration test uses an isolated process to avoid concurrent tracing call-site
registration.

## Driving an application session

Compile the selected locale chain once with Escutcheon. Pass that bundle, the
application and a shared text layout service to `Session::new`. Open a declared
window with a distinct logical identity and route host events by the returned
handle. Send a configuration before expecting content. A redraw retries
presentation without repeating the last command. Only a successful host close
releases the session's handle. After a partial quit, remaining windows can
still receive close requests.

The headless shell retains the last frame per live window, 256 dispatch records
and up to 32 pending wake tokens per mailbox. Producers receive a delivery
error on overflow. Drop the receiver at shutdown. Applications can request up
to 64 additional damage regions before Clerestory requests a whole frame.

Use `cargo test -p cabochon-clerestory` to exercise routing and generated focus
sequences. The host may install a recorder and call `describe_command_metrics`.
Each command attempt emits a `clerestory.dispatch` span and increments
`clerestory_command_dispatch_total` with outcome `disabled`, `unhandled`,
`veto` or `handled`. No command names or field values become labels.

### Rendering furniture and editing properties

The host consumes one `FrameUpdate` containing the resolved window, its
accessible tree and optional input-method rectangle. Keep them together so a
failed presentation cannot publish new targets over old geometry. Use the
frame's `document` for export. The window controls and an optional application
scene form this document. Menus, inspector and modal surfaces stay outside it.
Display positions are in scene units. Convert pointer coordinates through the
frame mapping before calling `AccessibleNode::hit`.

Implement `Application::inspector` to supply text properties and
`Application::set_property` to accept changes atomically. A field has a
4096-byte single-line limit including provisional input. Supply dynamic label
or status text through `Application::label`. Run
`cargo test -p cabochon-clerestory --test furniture` to check the scripted
application, generated panel layouts and localized snapshots.

### Scripted hello-window checks

`cargo test -p cabochon-hello-window` drives the executable outside the
repository with the default embedded bundle and a directory override.
`mockable::DefaultEnv` supplies `LC_ALL`, `LC_MESSAGES` and `LANG` in that
order when no explicit locale is supplied. Run sessions allow a regular DejaVu
Sans system fallback on Debian and Fedora after the bundled faces. Exports
default to bundled faces alone.

The script reader accepts a regular UTF-8 file up to 64 KiB and 256 lines.
Logos and Chumsky validate the entire script before the first event. Each line
names one operation. Use `key F1`, `menu 2`, `item 2 0`, `text "two words"`,
`ime-on`, `preedit ni`, `commit 你`, `ime-off` or `close`. Positions start at
zero in resource order. Quit and the final close stop processing. The child
reports dispatch outcomes and window counts on standard output.

The export adapter stages the bundle with `cap-tempfile`. Only
`export::publish` may use the Linux `rustix` rename exchange for forced
replacement. Only `export::wire` serializes the application manifest and
combines the accessible controls with Burin's semantic output.

### Exercise hosted sessions

Install Weston with its headless backend and kiosk shell, D-Bus, AT-SPI, Xvfb,
xauth, xdotool, `libxkbcommon-x11`, Python 3 with the AT-SPI GObject bindings,
GNU `timeout` and `cargo-nextest`. Run `make test-hosted` on Linux. This target
uses the same nightly, LLVM, inherited flags, parallel frontend and pinned
Linux linker as `make test`. Each Wayland test starts its own compositor and
session bus. The native input test runs in an isolated Xvfb display. Allow five
seconds for the socket and 45 seconds for the application, plus three seconds
for forced termination. The launcher clears X11 and inherited Wayland
connections before selecting the private display.

Ordinary tests omit these cases. The coverage build sets `cfg(coverage)` and
includes them with the existing coverage linker and instrumentation. Both
coverage workflows provision the desktop packages. The separate hosted job also
checks development builds. Replay fingerprints cover every AccessKit
transaction in presentation order. Compare only runs of the same executable,
locale, fonts and surface dimensions. These opaque numbers can change across
builds and have no persistent meaning.

During interactive operation, the adapter uses `winit` for events, AccessKit
for accessibility and `softbuffer` for presentation. Keep platform types
private to these adapters. Open the display once on the main thread. A delivery
failure ends the event loop without resending a command.

The AT-SPI test reads the label, entry and buttons back from the session bus
and invokes About, OK, File and Quit. A private bus configuration registers
only AT-SPI for activation. The memory settings backend keeps this session
independent of desktop preferences. On Xvfb a separate test types in the
inspector, opens File with a pointer and exports the edited greeting.
