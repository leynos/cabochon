# Documentation contents

[Documentation contents](contents.md) is the index for Cabochon's documentation
set.

## Project guides

- [Escutcheon resources version 1](escutcheon-v1.md) describes application
  bundles and language fallback.

- [Currency authoring contract version 1](currency-contract-v1.md) fixes the
  shared example for comparing language bindings.

- [Lapidary scene document version 1](lapidary-scene-document-v1.md) specifies
  the exchange format for scene authors.
- [User guide](users-guide.md) explains how to use the generated project and
  its public build and test commands.
- [Developer guide](developers-guide.md) explains the local workflow and
  implementation tooling for contributors.
- [Repository layout](repository-layout.md) explains the generated project's
  top-level files, directories, and ownership boundaries.
- [Terms of reference](terms-of-reference.md) defines Cabochon's problem
  space, audiences, scope boundaries, constraints, and unresolved questions.
- [Cabochon technical design](cabochon-design.md) defines the GEM-inspired
  application and graphics substrate, Enfilade object contracts, security
  model, hosted boundary, and verification invariants.
- [Reflective object protocol](object-protocol-design.md) proposes typed
  dispatch, versioned bindings, activation and recovery.
- [Developer workbench](developer-workbench-design.md) follows the converter
  through inspection, evaluation, interface design and debugging.
- [Language toolkit](language-toolkit-design.md) compares language paths,
  shared execution and independent distribution.
- [Cabochon context](context.md) defines the shared domain vocabulary used by
  the terms of reference and technical design.
- [Roadmap](roadmap.md) sequences Cabochon's delivery as GIST-oriented,
  user-facing vertical slices.
- [Documentation style guide](documentation-style-guide.md) defines the
  spelling, structure, Markdown, Architecture Decision Record (ADR), Request
  for Comments (RFC), migration-guide, and roadmap conventions used by this
  documentation set.

## Decision records

Decision records live under `docs/adrs/` as `adr-nnnn-title-slug.md`, per the
[ADR naming convention](documentation-style-guide.md#naming-convention).

- [ADR 0001: Adopt a runtime-first product scope](adrs/adr-0001-adopt-a-runtime-first-product-scope.md)
  records the hosted proving ground and the evidence gate for desktop work.
- [ADR 0002: Keep the hosted runtime independent of the shell](adrs/adr-0002-keep-the-hosted-runtime-independent-of-the-shell.md)
  records the hexagonal runtime boundary shared by host desktops and a future
  Cabochon shell.
- [ADR 0003: Separate discovery, authority, and mutation](adrs/adr-0003-separate-discovery-authority-and-mutation.md)
  records capability, transaction, portal, audit, and export invariants.
- [ADR 0004: Require interoperable authoring paths](adrs/adr-0004-require-interoperable-authoring-paths.md)
  records the shared object contract for direct Rust and an accessible path.
- [ADR 0005: Expose live-relationship state explicitly](adrs/adr-0005-expose-live-relationship-state-explicitly.md)
  records the persisted dependency and failure-visibility contract.
- [ADR 0006: `main` owns coverage publication](adrs/adr-0006-main-owns-coverage-publication.md)
  records the split between the pull-request ratchet and the CodeScene
  publisher on `main`.
- [ADR 0007: Make the GEM substrate a production boundary](adrs/adr-0007-make-the-gem-substrate-a-production-boundary.md)
  records Clerestory, Lapidary, Burin, and Escutcheon as production contracts
  in hosted mode while Mullion stays deferred.
- [ADR 0008: Keep Enfilade out of rendering authority](adrs/adr-0008-keep-enfilade-out-of-rendering-authority.md)
  records that Cabochon display, print, export, thumbnail, clipboard, and
  accessibility output crosses Lapidary and Burin contracts.
- [ADR 0009: Use integer geometry and fixed-point transforms](adrs/adr-0009-use-integer-geometry-and-fixed-point-transforms.md)
  proposes exact physical units and a common rounding rule.
- [ADR 0010: Compile application resources](adrs/adr-0010-compile-application-resources.md)
- [ADR 0011: Replay one resolved scene](adrs/adr-0011-replay-one-resolved-scene.md)
  proposes shared shaping and immutable workstation inputs.
- [ADR 0012. Keep window policy in Clerestory](adrs/adr-0012-keep-window-policy-in-clerestory.md)
  proposes host-independent window and command policy.
- [ADR 0014: Separate object identity from presentation](adrs/adr-0014-separate-object-identity-from-presentation.md)
  defines source history, placement identity, graph copying and restoration.
- [ADR 0015: Publish one transaction decision](adrs/adr-0015-publish-one-transaction-decision.md)
  defines preparation, atomic visibility and restart recovery.

- [ADR 0016: Start with compact currency declarations](adrs/adr-0016-start-with-compact-currency-declarations.md)
  selects the first accessible currency binding alongside Rust.
- [ADR 0017. Retain portable project records](adrs/adr-0017-local-project-log.md)
- [ADR 0018. Narrow live tools](adrs/adr-0018-narrow-live-tools.md)
- [ADR 0019. Keep formula scope](adrs/adr-0019-keep-formula-scope.md)
- [ADR 0020. Bind behaviour through object protocols](adrs/adr-0020-bind-behaviour-through-object-protocols.md)
  proposes a shared boundary for live development.
- [Knowledge workflow comparison](knowledge-workflows.md)
  compares document continuity and recovery in two environments.

## Execution plans

- [Live development design plan](execplans/live-development-design.md)
  tracks the phase 7 documentation proposal.
- [Hosted object workspace](execplans/hosted-object-workspace.md) coordinates
  phases 1–4 and records acceptance and delivery order.
- `execplans/` holds the approved task-level plans for roadmap step 1.0, which
  settles the Clerestory, Escutcheon, Lapidary, and Burin contracts. Implement
  them in this order:
  - [1.0.3: Lapidary scene contract](execplans/1-0-3-lapidary-scene-contract.md)
    defines the minimum scene contract, converts the workspace, installs the
    prover tooling, and delivers the proved scene model.
  - [1.0.4: Burin output contract](execplans/1-0-4-burin-output-contract.md)
    renders one scene to every output and proves cross-target parity.
  - [1.0.2: Escutcheon](execplans/1-0-2-escutcheon-resource-format.md)
    defines the minimum resource format, compiles localizable resources, and
    can proceed in parallel with 1.0.4.
  - [1.0.1: Clerestory](execplans/1-0-1-clerestory-application-contract.md)
    defines the minimum application contract and runs the resource-defined
    hello-window application in a host desktop.

## Rust reference material

- [Reliable testing in Rust via dependency injection](reliable-testing-in-rust-via-dependency-injection.md)
  explains how to keep tests deterministic by injecting environment, clock,
  filesystem, and other external dependencies.
- [Rust doctest Don't Repeat Yourself guide](rust-doctest-dry-guide.md)
  explains how to write maintainable, executable Rust documentation examples.
- [Rust testing with `rstest` fixtures](rust-testing-with-rstest-fixtures.md)
  explains fixture-based, parameterized, and asynchronous testing with `rstest`.

## Engineering practice

- [Complexity antipatterns and refactoring strategies](complexity-antipatterns-and-refactoring-strategies.md)
  explains cognitive complexity, the bumpy-road antipattern, and refactoring
  approaches for maintainable code.
- [Scripting standards](scripting-standards.md) explains the preferred Python
  scripting stack, command execution patterns, and test expectations for helper
  scripts.
