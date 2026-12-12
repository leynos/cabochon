# Cabochon roadmap

This roadmap translates `docs/cabochon-design.md` into an outcome-oriented
delivery sequence. It does not promise dates. Each phase carries a testable
GIST idea, each step is a workstream that tests part of that idea, and each
task is a review-sized execution unit.

The roadmap begins with contracts that would otherwise force rework. Later
phases deliver vertical slices: the currency object, the knowledge workspace,
cross-application embeds, and the formula tool. Architecture Decision Records
(ADRs) live under `docs/adrs/` when written.

## 1. Settle the contracts that make one object environment possible

Idea: if Cabochon settles identity, authority, transaction, and authoring-path
contracts before application work, each vertical slice can extend one object
environment instead of building a private framework.

### 1.0. Establish the GEM substrate contracts

This step answers what every Cabochon application can rely on before
Enfilade-specific behaviour enters the picture. It makes the Clerestory,
Escutcheon, Lapidary, and Burin boundaries production contracts in hosted mode,
per ADR 0007. See `cabochon-design.md` §§3 and 8.1-8.4.

- [x] 1.0.1. Define the minimum Clerestory application contract.
  - Cover windows, menus, commands, standard dialogs, focus, keyboard
    traversal, inspector panels, accessibility roles, and host-shell
    adaptation.
  - Complete: the
    [hosted sample](../crates/cabochon-hello-window/tests/hosted.rs)
    runs without Enfilade and exercises native input and accessible actions.
- [x] 1.0.2. Define the minimum Escutcheon resource format.
  - Cover menus, strings, icons, command metadata, shortcuts, dialog layout,
    and localization hooks.
  - Complete: the sample compiles its
    [application resources](../crates/cabochon-hello-window/resources/hello.escutcheon.kdl)
    and accepts external resource changes without recompilation.
- [ ] 1.0.3. Define the minimum Lapidary scene contract.
  - Cover rectangles, paths, text runs, images, clipping, transforms, hit
    regions, invalidation, physical units, and output intent.
  - Success: one scene renders consistently to display, PDF-oriented output,
    thumbnail, raster export, print-oriented output, accessibility extraction,
    clipboard geometry, and hit-testing output. Generated scenes varying
    clipping, text, transforms, hit regions, and output intents preserve scene
    semantics on round trip and agree across targets within declared
    tolerances; invalidation leaves no stale pixels or redraw outside damage.
- [ ] 1.0.4. Define the minimum Burin output contract.
  - Cover interactive rendering, PDF export, raster export, thumbnailing,
    accessibility extraction, clipboard geometry, renderer failure, and
    print-oriented output preparation.
  - Success: output tests compare geometry, text placement, clipping, and
    metadata across targets, including hit-testing geometry against shared
    scene hit regions. See `cabochon-design.md` §13.1.

### 1.1. Ratify stable identity and runtime boundaries

This step answers what remains stable when Cabochon runs under GNOME, KDE
Plasma, or its future shell. The outcome fixes crate ownership and prevents the
hosted runtime from becoming disposable scaffolding. See `cabochon-design.md`
§§4-7 and §15.

- [x] 1.1.1. Record stable object identity and presentation separation in an
  ADR.
  - Define object lifetime, revision semantics, duplication, derivation, and
    presentation identity.
  - Complete:
    [ADR 0014](adrs/adr-0014-separate-object-identity-from-presentation.md)
    defines durable identity, history and independent presentation instances.
- [x] 1.1.2. Record the hosted-runtime and future-shell boundary in an ADR.
  - Define which responsibilities remain in the runtime and which belong to a
    host or shell adapter.
  - Complete:
    [ADR 0002](adrs/adr-0002-keep-the-hosted-runtime-independent-of-the-shell.md)
    keeps domain contracts independent of GNOME, KDE Plasma, and compositors.
- [x] 1.1.3. Establish the workspace crate structure around those boundaries.
  - Requires 1.1.1 and 1.1.2.
  - Document every new abstraction's ownership and reuse policy in
    `cabochon-design.md` and `repository-layout.md` before implementation.
  - The Enfilade graph checks publication and undo in memory. Durable
    recovery and portal mediation remain open.
  - Complete: workspace gates cover the hosted and headless boundaries.
    The [dependency contract](../tests/substrate_dependency_contract.rs)
    checks every member against its permitted dependencies.

### 1.2. Decide discovery, authority, and mutation contracts

This step answers whether a tool can be discoverable without receiving ambient
authority and whether cross-object mutations can recover from provider failure.
Its outcome gates every tool-aware workflow. See `cabochon-design.md` §§5, 7.2,
7.4, 8.6-8.8, and 12-13.

- [x] 1.2.1. Validate selector discovery and capability grants.
  - Requires 1.1.1.
  - Define grant scope, expiry, delegation, denial, and audit fields.
  - Start from
    [ADR 0003](adrs/adr-0003-separate-discovery-authority-and-mutation.md),
    which defines grant, denial, transaction, audit, portal, and export
    invariants.
  - Complete:
    [generated dispatch cases](../crates/cabochon-runtime/tests/broker/scopes.rs)
    check that invocation authority never exceeds the presented grant,
    including revocation and expiry of delegated grants.
- [x] 1.2.2. Specify the transaction state machine and recovery contract.
  - Requires 1.1.1.
  - Model prepare, commit, abort, provider crash, and runtime restart.
  - Complete: [ADR 0015](adrs/adr-0015-publish-one-transaction-decision.md)
    defines recovery. The [two-provider model](../crates/cabochon-runtime/tests/recovery.rs)
    finds no partially visible commit and detects two faulty adapters.
- [x] 1.2.3. Implement contract-test harnesses for object providers.
  - Requires 1.2.1 and 1.2.2.
  - Cover descriptor discovery, selector invocation, capability denial,
    revision conflict, transaction recovery, and unknown-field preservation.
  - Complete: the [provider kit](../crates/cabochon-provider-testkit/)
    exercises [public operations](../crates/cabochon-runtime/tests/provider.rs)
    without depending on runtime internals.

### 1.3. Compare developer authoring paths

This step answers which route gives Python- or JavaScript-aware developers a
rewarding first result while preserving a direct Rust path. The result is an
ADR, not three permanent runtimes. See `cabochon-design.md` §§7.1, 9.1, and 15.

- [x] 1.3.1. Define one language-neutral currency-object contract fixture.
  - Requires 1.1.1, 1.2.1, and 1.2.2.
  - Specify identity, base currency, selectors, capabilities, transactions,
    presentations, and document insertion without committing to syntax.
  - Complete: the [version 1 contract](currency-contract-v1.md) and
    [shared fixture](../tests/fixtures/currency-v1.json) define the same
    observations for every authoring path.
- [x] 1.3.2. Prototype the currency object through direct Rust and
  selector-declaration prototypes, including one Objective Rust-shaped
  candidate.
  - Requires 1.3.1.
  - Complete: the
    [comparison](currency-contract-v1.md#reproducing-the-first-three-authoring-routes)
    records authored concepts, steps to first presentation, diagnostics and
    access to lower-level capabilities.
- [x] 1.3.3. Prototype the same object through one trait-oriented dynamic
  language surface.
  - Requires 1.3.1 and 1.2.2.
  - Preserve the same identity, selector, capability, transaction, and
    presentation semantics as the Rust route.
  - Complete: the
    [Rhai candidate](currency-contract-v1.md#reproducing-the-dynamic-route)
    shares all five semantics and edits Rust state through the broker.
- [x] 1.3.4. Select the initial authoring path in an ADR.
  - Requires 1.3.2 and 1.3.3.
  - Complete:
    [ADR 0016](adrs/adr-0016-start-with-compact-currency-declarations.md)
    records the comparison and transition to direct Rust.

## 2. Prove the object model with the currency exercise

Idea: if one currency object can retain identity across multiple presentations
and enter a document through both accessible and Rust authoring paths, the
developer model is coherent enough to support richer documents.

### 2.1. Deliver a persistent currency object end to end

This step answers whether identity, provider activation, persistence, and
presentation contracts form a usable loop. See `cabochon-design.md` §§7-10.

- [ ] 2.1.1. Implement object envelopes, revisions, and provider-owned payload
  storage.
  - Requires steps 1.1-1.3.
  - Preserve unknown fields and unknown object types through round trips.
  - Test revision history and import as
    [ADR 0014](adrs/adr-0014-separate-object-identity-from-presentation.md)
    requires.
  - Success: property-generated export/import cycles retain object identity and
    reachable links.
- [ ] 2.1.2. Implement the currency provider and two currency presentations.
  - Requires 2.1.1, 1.0.3, and 1.0.4.
  - Use the authoring path selected by 1.3.4 and provide the equivalent direct
    Rust route.
  - Render at least one shared presentation contract through one Lapidary scene
    and the Burin output contracts to an interactive view, a thumbnail, a
    PDF-oriented export, raster export, clipboard geometry, accessibility
    geometry, and hit-testing output.
  - Success: both routes produce objects satisfying the same provider contract.
- [ ] 2.1.3. Implement a minimal document host that inserts and reopens a
  currency embed.
  - Requires 2.1.2, 1.0.1, and 1.0.2.
  - Present the host inside a Clerestory window whose menu, commands, and
    strings come from Escutcheon resources. See `cabochon-design.md` §9.1.
  - Render the document presentation containing that same currency contract
    through the shared Lapidary scene and Burin output contracts to
    print-oriented output.
  - Success: reopening retains object identity and presentation choice rather
    than importing a rendered copy, and interactive, thumbnail, PDF, print,
    raster export, clipboard, accessibility, and hit-testing outputs preserve
    the embed's shared scene geometry and metadata.

### 2.2. Make the first interaction inspectable and recoverable

This step answers whether the canonical exercise teaches the next layer rather
than hiding it. It also tests failure behaviour before richer providers arrive.
See `cabochon-design.md` §§9.1, 11, and 14.

- [ ] 2.2.1. Expose object identity, selectors, presentations, and capabilities
  in a developer inspector.
  - Requires 2.1.3.
  - Success: the inspector traces a currency embed back to its provider and
    declared selector contract.
- [ ] 2.2.2. Add bounded diagnostics for missing providers, denied
  capabilities, malformed payloads, and revision conflicts.
  - Requires 2.1.3.
  - Success: each failure preserves the last committed object and explains the
    unavailable operation.
- [ ] 2.2.3. Add an end-to-end currency exercise for hosted and direct-runtime
  modes.
  - Requires 2.2.1 and 2.2.2.
  - Exercise accessible authoring, direct Rust, provider restart, capability
    denial, and document reopen combinations.
  - Success: both modes expose the same object identity and outcome.

## 3. Deliver the personal knowledge proving ground

Idea: if notes can contain editable dataframes, Mermaid diagrams, and bitmap
objects without flattening them, Cabochon can provide useful individual value
before becoming a desktop environment.

### 3.1. Deliver interconnected notes with semantic embeds

This step answers whether documents can own structure while embedded objects
retain independent identity. The result informs editor and project boundaries.
See `cabochon-design.md` §§7.1, 7.3, 9.2, and 10.

- [ ] 3.1.1. Implement note documents, links, and the project tree.
  - Requires phase 2.
  - Preserve link identity across note renames and moves.
  - Success: a project exports, imports, and reopens with its note graph intact.
- [ ] 3.1.2. Implement the common embed envelope and presentation placeholder.
  - Requires 3.1.1.
  - Handle available, opaque, unavailable, stale, and malformed object states.
  - Success: provider removal never deletes or silently flattens an embed.
- [ ] 3.1.3. Add document editing transactions and undo across note and embed
  operations.
  - Requires 3.1.2.
  - Success: insertion, removal, move, and presentation change undo without
    changing the embedded object's identity.
- [ ] 3.1.4. Duplicate a note, with or without the objects it includes.
  - Requires 3.1.3.
  - Allocate fresh identities and rewrite links as
    [ADR 0014](adrs/adr-0014-separate-object-identity-from-presentation.md)
    defines.
  - Success: generated cyclic graphs keep their structure and external targets,
    a bounded Kani check covers link rewriting, and a failed copy publishes
    nothing.

### 3.2. Add focused dataframe, diagram, and bitmap editors

This step answers whether separate applications can edit one document's rich
objects through shared contracts rather than private file formats. See
`cabochon-design.md` §§6, 8.9, and 9.2.

- [ ] 3.2.1. Implement a bounded dataframe provider and focused editor.
  - Requires 3.1.2.
  - Cover typed scalar cells, rows, columns, selections, and document embeds.
  - Success: the same dataframe opens in the note and focused editor without
    conversion.
- [ ] 3.2.2. Implement a Mermaid source provider and focused logical-diagram
  editor.
  - Requires 3.1.2.
  - Preserve source text, render diagnostics, and semantic object identity.
  - Success: valid diagrams pass `make nixie`; invalid diagrams remain editable
    and produce source-located errors.
- [ ] 3.2.3. Implement a bitmap provider and focused paint editor.
  - Requires 3.1.2.
  - Bound initial operations to those needed to prove editable embedding.
  - Success: edits update every presentation of the same bitmap object.
- [ ] 3.2.4. Add cross-application end-to-end and combinatorial coverage.
  - Requires 3.2.1, 3.2.2, and 3.2.3.
  - Cover editor availability, provider restart, project reopen, undo, host
    desktop mode, and opaque-object combinations.
  - Success: no covered transition changes identity or silently drops content.

### 3.3. Validate individual value against representative knowledge work

This step answers whether the proving ground is useful rather than merely
architecturally interesting. Its evidence decides whether later slices deepen
the workspace or revisit the product premise. See `terms-of-reference.md` §§5-7
and `cabochon-design.md` §9.2.

- [ ] 3.3.1. Define representative note, dataframe, diagram, and bitmap
  workflows for evaluation.
  - Requires step 3.2.
  - Compare semantic continuity, application switching, and recovery with an
    established Obsidian workflow.
- [ ] 3.3.2. Instrument task completion, context switches, stale embeds, and
  provider failures without collecting document content.
  - Requires 3.3.1.
  - Success: evaluation data answers whether Cabochon's continuity claim holds.
- [ ] 3.3.3. Record the proving-ground outcome and scope decision.
  - Requires 3.3.2.
  - Success: an ADR accepts, narrows, or rejects the next vertical slice based
    on observed individual value.

## 4. Prove tool-aware cross-document behaviour

Idea: if a formula tool can operate at the point of use over values in notes,
dataframes, and diagrams without ambient authority, Cabochon's tool-aware model
offers value that an application-local plugin system cannot provide.

### 4.1. Settle live-relationship semantics

This step answers what users see when sources update, move, disappear, or lose
authorization. It closes the largest unresolved user contract before live data
ships. See `cabochon-design.md` §§7.3, 11, and 15.

- [ ] 4.1.1. Validate and refine the live-relationship state machine.
  - Requires 3.3.3.
  - Define current, refreshing, stale, broken, and denied states.
  - Treat recoverability as a transition back to current that preserves the
    last successful result, not as a standalone state.
  - Start from
    [ADR 0005](adrs/adr-0005-expose-live-relationship-state-explicitly.md).
  - Success: every source-change and failure transition refines the accepted
    safety states into one visible result.
- [ ] 4.1.2. Model refresh, move, denial, provider crash, and recovery
  sequences.
  - Requires 4.1.1.
  - Success: bounded exploration finds no silent transition from a valid value
    to an invented or unauthorized value.

### 4.2. Deliver formula discovery and live evaluation

This step answers whether selector-based applicability can produce a useful
point-of-use tool across object types. See `cabochon-design.md` §§7.2-7.4, 8.7,
and 9.3.

- [ ] 4.2.1. Define addressable scalar and currency selector contracts.
  - Requires 4.1.1.
  - Apply the contracts to currency objects, dataframe cells, note entities,
    and diagram elements.
- [ ] 4.2.2. Implement contextual tool queries and formula-tool presentation.
  - Requires 4.2.1.
  - Success: compatible selections expose the formula tool without a global
    services menu; incompatible selections do not.
- [ ] 4.2.3. Implement live formula evaluation through capability-checked
  transactions.
  - Requires 4.1.2 and 4.2.2.
  - Success: source updates follow the accepted state machine and denied reads
    reveal no value.
- [ ] 4.2.4. Add end-to-end capability, failure, and application-switching
  coverage.
  - Requires 4.2.3.
  - Exercise source type, host application, grant state, source move, provider
    crash, and runtime restart combinations.
  - Success: high-risk denial, crash, and restart triples preserve the security
    and transaction invariants.

## 5. Package the hosted runtime for real desktop use

Idea: if Cabochon installs, activates, and behaves like a good citizen under
GNOME and KDE Plasma, users can adopt its document environment before deciding
whether to adopt its desktop.

### 5.1. Integrate with host desktop boundaries

This step answers whether the runtime can rely on normal host facilities
without diluting Cabochon's object contracts. See `cabochon-design.md` §§5-6,
8.6, 11, and 14.

- [ ] 5.1.1. Implement per-user runtime activation, shutdown, and crash
  recovery.
  - Requires phase 4.
  - Success: applications reconnect after restart without losing committed
    objects or exposing prepared transactions.
- [ ] 5.1.2. Route supported host-resource requests through XDG portals.
  - Requires 5.1.1.
  - Cover file access, notifications, printing, and capture only when required
    by the proving-ground workflows.
- [ ] 5.1.3. Package Cabochon applications and runtime for isolated GNOME-like
  and KDE-like acceptance environments.
  - Requires 5.1.2.
  - Success: install, first run, update, and removal leave the host desktop's
    configuration intact.
- [ ] 5.1.4. Add hosted-environment end-to-end coverage.
  - Requires 5.1.3.
  - Exercise sandboxed and unsandboxed applications, portal denial, runtime
    restart, and provider upgrade combinations.

### 5.2. Establish the adoption decision

This step answers whether the hosted product has earned further investment in a
full desktop shell. See `terms-of-reference.md` §§6-8 and `cabochon-design.md`
§§9 and 15.

- [ ] 5.2.1. Define user-facing, operational, and strategic acceptance
  thresholds from hosted-product evidence.
  - Requires 5.1.4.
  - Keep individual benefit as the scope gate.
- [ ] 5.2.2. Record whether Cabochon proceeds to a full desktop shell.
  - Requires 5.2.1.
  - Success: an ADR accepts, defers, or rejects shell work without changing the
    hosted runtime contract.

## 6. Evaluate deferred extensions after the hosted promise

Idea: if the hosted runtime already provides trustworthy individual value,
Cabochon can evaluate broader work on evidence instead of letting desktop scope
consume the proving ground.

### 6.1. Evaluate a full Cabochon desktop

This step begins only if 5.2.2 accepts shell work. It tests whether compositor
ownership materially improves the document and tool experience. See
`cabochon-design.md` §§6 and 15.

- [ ] 6.1.1. Decide the compositor and GPU renderer implementation through
  ADR-backed spikes.
  - Requires 5.2.2 to accept shell work.
  - Compare reuse of the hosted runtime, protocol coverage, accessibility, and
    maintenance burden.
- [ ] 6.1.2. Deliver one shell-hosted knowledge-workspace acceptance slice.
  - Requires 6.1.1.
  - Success: the shell adds measurable user value without forking object,
    capability, or transaction contracts.

### 6.2. Evaluate broader document types and organization-only features

These items stay deferred until the agreed individual product works. See
`terms-of-reference.md` §6.2 and `cabochon-design.md` §2.2.

- [ ] 6.2.1. Rank additional document types by direct individual benefit.
  - Requires phase 5.
  - Reject candidates that do not strengthen semantic continuity.
- [ ] 6.2.2. Reconsider organization-only policy or fleet capabilities only
  after an individual use case exists.
  - Requires phase 5.
  - Success: no enterprise capability enters scope solely because an
    organization requested it.
