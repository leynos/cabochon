# Repository layout

This document describes the generated Cabochon repository layout. It is the
canonical reference for where source code, tests, configuration, automation,
and long-lived documentation belong.

## Top-level tree

The tree below shows the generated repository structure. It is intentionally
compact and omits build output such as `target/`.

```plaintext
.
├── .cargo/
│   └── config.toml
├── .github/
│   ├── dependabot.yml
│   └── workflows/
│       ├── ci.yml
│       ├── coverage-main.yml
│       └── release.yml
├── docs/
│   ├── adrs/
│   │   ├── adr-0001-adopt-a-runtime-first-product-scope.md
│   │   └── ...
│   ├── contents.md
│   ├── developers-guide.md
│   ├── documentation-style-guide.md
│   ├── repository-layout.md
│   ├── users-guide.md
│   └── ...
├── crates/
│   ├── cabochon-burin/
│   ├── cabochon-enfilade/
│   ├── cabochon-fonts/
│   ├── cabochon-lapidary/
│   ├── cabochon-provider-testkit/
│   ├── cabochon-runtime/
│   └── cabochon-substrate-testkit/
├── scripts/
│   ├── check-build-tools.sh
│   ├── clang-pinned-mold.sh
│   ├── install-build-tools.sh
│   └── resolve-build-target.sh
├── src/
│   ├── lib.rs
│   └── main.rs
├── tests/
│   └── ...
├── tools/
│   └── mold/
│       ├── SHA256SUMS
│       └── VERSION
├── AGENTS.md
├── Cargo.toml
├── LICENSE
├── Makefile
├── README.md
├── clippy.toml
├── codecov.yml
└── rust-toolchain.toml
```

## Path responsibilities

- `crates/cabochon-enfilade/` owns opaque object and revision tokens, provider
  names and checked in-memory history. Runtime coordinators may submit a
  complete publication batch. Storage adapters may read history for
  persistence. Host and rendering crates must not depend on this crate.
- `crates/cabochon-burin/` adapts scenes to output devices. Rendering
  dependencies stay behind workstation interfaces.
- `crates/cabochon-fonts/` distributes deterministic text fixtures and their
  licences. Callers register the bytes explicitly.
- `crates/cabochon-lapidary/` owns device-independent geometry for presentation
  authors and output adapters, including the text layout port and resolved face
  data. The resolver owns clipping, hit geometry, paint order, accessibility
  and damage. It cannot depend on a provider or host.
- `tests/fixtures/currency-v1.json` belongs to the provider contract tests.
  Authoring candidates share this independent example. Production providers
  cannot use its expected answers to implement a selector or presentation.
- `crates/cabochon-provider-testkit/` checks public provider behaviour.
  Provider integration tests may depend on the kit for development only.
- `crates/cabochon-runtime/tests/authoring/` owns the temporary language
  comparison and its fixture driver. Only the authoring integration test
  composes these candidates. No candidate defines runtime authority.
- `crates/cabochon-runtime/` owns the trusted session broker, linked selector
  registry and pre-dispatch transaction checks. Application adapters supply the
  authenticated subject and target binding. Providers contribute static
  declarations and receive only checked invocations.
- `crates/cabochon-substrate-testkit/` owns cross-crate fixtures for integration
  tests only. Its monospace adapter supplies synthetic glyph geometry.
  Production, build and unit-test code cannot import it.
- `verus/` contains the geometry proof entry point and the winding and selection
  models. Tool revisions under `tools/` govern separate Kani and Verus checks.
- `.cargo/config.toml`: Configures the default LLVM development backend,
  parallel frontend, and Linux linker. Cranelift is disabled and opt-in only,
  under review on 14 May 2027
  ([estate ADR](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md)).
- `.github/dependabot.yml`: Configures automated dependency update checks.
- `.github/workflows/ci.yml`: Runs the generated project's continuous
  integration checks.
- `.github/workflows/coverage-main.yml`: Owns persistent main-branch coverage
  publication and declares the `codescene` environment. It exists. GitHub
  read-back confirms its deployment allow-list permits only `main` and
  administrator bypass is enabled. Secret placement there and removal from
  repository-level secrets remain unverified because GitHub returned HTTP 403
  for secret-name listings. Publisher run
  [38128492817](https://github.com/leynos/cabochon/actions/runs/38128492817)
  succeeded for coverage, ratchet-baseline saving, and CodeScene upload; this
  run does not establish the token's storage location.
- `.github/workflows/release.yml`: Builds and publishes binary release
  artefacts for the application flavour.
- `docs/`: Holds long-lived reference documentation, guides, style rules, and
  design material.
- `docs/contents.md`: Indexes the documentation set and should be updated when
  documentation files are added, renamed, or removed.
- `docs/users-guide.md`: Explains how to use the generated project and its
  public build and test commands.
- `docs/developers-guide.md`: Explains the contributor workflow and local
  tooling used to work on the generated project.
- `docs/repository-layout.md`: Documents the repository tree and path
  responsibilities.
- `docs/documentation-style-guide.md`: Defines the spelling, structure,
  Markdown, decision-record, and roadmap conventions used across the
  documentation set.
- `docs/adrs/`: Holds Architecture Decision Records (ADRs) in any status,
  named `adr-nnnn-title-slug.md`, with the number zero-padded to four digits.

- `src/lib.rs`: Contains library support for application logic and doctested
  examples.
- `src/main.rs`: Contains the application entrypoint and top-level executable
  wiring.

- `tests/`: Holds integration and behavioural tests that exercise public
  behaviour.
- `scripts/*build-tools.sh`: Installs and checks the binary and toolchain
  prerequisites of the development standard. Make owns their invocation.
- `scripts/clang-pinned-mold.sh`: Checks the adjacent pinned `ld.mold` and
  selects its directory for Linux development links through `clang`.
- `scripts/resolve-build-target.sh`: Classifies each Make Cargo invocation's
  compilation target with the pinned rustc for flags and linker preflight.
- `tools/mold/`: Pins the supported Linux `mold` release and archive checksums.
- `AGENTS.md`: Provides repository-specific working instructions for agents and
  contributors.
- `Cargo.toml`: Defines package metadata, dependencies, lint policy, and Cargo
  configuration.
- `LICENSE`: Records the project licence text.
- `Makefile`: Provides the public build, lint, test, coverage, and
  documentation validation commands.
- `README.md`: Introduces the project and gives the shortest useful
  getting-started path.
- `clippy.toml`: Configures Clippy lint behaviour that is not expressed
  directly in `Cargo.toml`.
- `codecov.yml`: Configures coverage reporting behaviour.
- `rust-toolchain.toml`: Pins the Rust toolchain channel and required
  components.

## Ownership boundaries

- Keep generated source code under `src/`. Add modules below `src/` when a
  feature grows beyond a small entrypoint or crate root.
- Keep black-box integration tests and externally observable workflow tests
  under `tests/`.
- Keep reusable documentation under `docs/`. Update `docs/contents.md` whenever
  a documentation file is added, renamed, or removed.
- Keep build and validation entrypoints in `Makefile`; prefer adding or
  extending a Make target over documenting an ad hoc command.
- Keep continuous integration workflow changes under `.github/workflows/` and
  dependency-update policy under `.github/dependabot.yml`.
- Do not commit generated build output such as `target/`, coverage artefacts,
  or local editor state.

## Updating this document

Update this document when the repository gains a new top-level directory, a new
long-lived documentation category, a new workflow file, or a changed ownership
boundary that would otherwise make the tree misleading.

### Escutcheon

`crates/cabochon-escutcheon` owns the versioned application resource schema,
source adapters, diagnostic locations, command and shortcut catalogue,
localized messages and icon conversion. Applications and the resource checker
consume the same compiler. Rendering, event routing and object access belong to
clients. No resource declaration grants authority.

### Application sessions

`crates/cabochon-clerestory` owns toolkit-independent session policy.
Application adapters supply commands and content. Host adapters deliver events
and present resolved scenes. Reuse the headless adapter for scripted checks
without importing it into window or input policy.

### Resource-driven sample application

`crates/cabochon-hello-window` owns the example application, its canonical
resource bundle, script driver and publication of a conformance export. The
sample composes the public substrate contracts without depending on Enfilade.
Other applications reuse those contracts and keep independent resources.

### Hosted presentation

`crates/cabochon-clerestory-hosted` owns the native event loop, input and scale
conversion, AccessKit publication and software surface. Only application entry
points should call its `run` function. The session owns the application and the
hosted adapter owns the window. The adapter exposes `ReplayTrace` for comparing
scripted headless sessions with hosted presentations. `scripts/test-hosted.sh`
starts a private compositor for a single test process.

### Project persistence

`crates/cabochon-store` is the coordinator's local persistence adapter.
Provider implementations supply opaque content and migration decisions.
Application entry points open an explicit project directory. Services hold
immutable snapshots or request a checked transition. Only this adapter
serializes project envelopes or touches the database. Reuse Enfilade history
for identity checks and keep access grants outside portable objects.

### Currency

`crates/cabochon-currency` provides compact and direct currency bindings, exact
presentation arithmetic and placement-independent scenes. Document hosts supply
presentation choices and grants. Keep file selection, window policy and native
handles outside the provider. Production rendering uses the host's text layout
and output adapters.

### Hosted documents

`crates/cabochon-desk` owns the hosted project application and the direct
exercise commands. The application composes providers through the broker. Keep
semantic placements and project operations independent of window resources,
native handles and command-line parsing.

`crates/cabochon-workspace` owns the note catalogue, ordered placements and
workspace editor commands. Keep archive and envelope conversion in the wire
adapter and resolve placements against the caller's immutable snapshot.
