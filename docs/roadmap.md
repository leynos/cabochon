# Cabochon roadmap

This roadmap translates `docs/cabochon-design.md` into an outcome-oriented
delivery sequence. It does not promise dates. Each phase carries a testable
GIST idea, each step is a workstream that tests part of that idea, and each
task is a review-sized execution unit.

The roadmap begins with contracts that would otherwise force rework. Later
phases deliver vertical slices: the currency object, the knowledge workspace,
cross-application embeds, and the formula tool. Architecture Decision Records
(ADRs) live under `docs/adrs/` when written.

[Phase 7](#7-build-and-change-live-objects-across-languages) is an independent
developer track. Follow its task dependencies alongside hosted packaging. Its
numbering preserves the existing shell and adoption decisions.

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
- [x] 1.0.3. Define the minimum Lapidary scene contract.
  - Cover rectangles, paths, text runs, images, clipping, transforms, hit
    regions, invalidation, physical units, and output intent.
  - The [workstation suite](../crates/cabochon-substrate-testkit/tests/pdf.rs)
    renders one scene consistently to display, PDF-oriented output,
    thumbnail, raster export, print-oriented output, accessibility extraction,
    clipboard geometry, and hit-testing output. Generated scenes varying
    clipping, text, transforms, hit regions, and output intents preserve scene
    semantics on round trip and agree across targets within declared
    tolerances; invalidation leaves no stale pixels or redraw outside damage.
- [x] 1.0.4. Define the minimum Burin output contract.
  - Cover interactive rendering, PDF export, raster export, thumbnailing,
    accessibility extraction, clipboard geometry, renderer failure, and
    print-oriented output preparation.
  - [Output tests](../crates/cabochon-substrate-testkit/tests/pdf/generated.rs)
    compare geometry, text placement, clipping, and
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

- [x] 2.1.1. Implement object envelopes, revisions, and provider-owned payload
  storage.
  - Requires steps 1.1-1.3.
  - Preserve unknown fields and unknown object types through round trips.
  - [Generated transfers](../crates/cabochon-store/tests/portable.rs) retain
    object identity and
    reachable links.
- [x] 2.1.2. Implement the currency provider and two currency presentations.
  - Requires 2.1.1, 1.0.3, and 1.0.4.
  - Use the authoring path selected by 1.3.4 and provide the equivalent direct
    Rust route.
  - Render at least one shared presentation contract through one Lapidary scene
    and the Burin output contracts to an interactive view, a thumbnail, a
    PDF-oriented export, raster export, clipboard geometry, accessibility
    geometry, and hit-testing output.
  - Both routes pass the
    [provider contract](../crates/cabochon-currency/tests/provider.rs).
- [x] 2.1.3. Implement a minimal document host that inserts and reopens a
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

- [x] 2.2.1. Expose object identity, selectors, presentations, and capabilities
  in a developer inspector.
  - Requires 2.1.3.
  - Success: the inspector traces a currency embed back to its provider and
    declared selector contract.
- [x] 2.2.2. Add bounded diagnostics for missing providers, denied
  capabilities, malformed payloads, and revision conflicts.
  - Requires 2.1.3.
  - Success: each failure preserves the last committed object and explains the
    unavailable operation.
- [x] 2.2.3. Add an end-to-end currency exercise for hosted and direct-runtime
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

- [x] 3.1.1. Implement note documents, links, and the project tree.
  - Requires phase 2.
  - Preserve link identity across note renames and moves.
  - Success: a project exports, imports, and reopens with its note graph intact.
- [x] 3.1.2. Implement the common embed envelope and presentation placeholder.
  - Requires 3.1.1.
  - Handle available, opaque, unavailable, stale, and malformed object states.
  - Success: provider removal never deletes or silently flattens an embed.
- [x] 3.1.3. Add document editing transactions and undo across note and embed
  operations.
  - Requires 3.1.2.
  - Success: insertion, removal, move, and presentation change undo without
    changing the embedded object's identity.

### 3.2. Add focused dataframe, diagram, and bitmap editors

This step answers whether separate applications can edit one document's rich
objects through shared contracts rather than private file formats. See
`cabochon-design.md` §§6, 8.9, and 9.2.

- [x] 3.2.1. Implement a bounded dataframe provider and focused editor.
  - Requires 3.1.2.
  - Cover typed scalar cells, rows, columns, selections, and document embeds.
  - Success: the same dataframe opens in the note and focused editor without
    conversion.
- [x] 3.2.2. Implement a Mermaid source provider and focused logical-diagram
  editor.
  - Requires 3.1.2.
  - Preserve source text, render diagnostics, and semantic object identity.
  - Success: valid diagrams pass `make nixie`; invalid diagrams remain editable
    and produce source-located errors.
- [x] 3.2.3. Implement a bitmap provider and focused paint editor.
  - Requires 3.1.2.
  - Bound initial operations to those needed to prove editable embedding.
  - Success: edits update every presentation of the same bitmap object.
- [x] 3.2.4. Add cross-application end-to-end and combinatorial coverage.
  - Requires 3.2.1, 3.2.2, and 3.2.3.
  - Cover editor availability, provider restart, project reopen, undo, host
    desktop mode, and opaque-object combinations.
  - Success: no covered transition changes identity or silently drops content.

### 3.3. Validate individual value against representative knowledge work

This step answers whether the proving ground is useful rather than merely
architecturally interesting. Its evidence decides whether later slices deepen
the workspace or revisit the product premise. See `terms-of-reference.md` §§5-7
and `cabochon-design.md` §9.2.

- [x] 3.3.1. Define representative note, dataframe, diagram, and bitmap
  workflows for evaluation.
  - Requires step 3.2.
  - Compare semantic continuity, application switching, and recovery with an
    established Obsidian workflow.
- [x] 3.3.2. Instrument task completion, context switches, stale embeds, and
  provider failures without collecting document content.
  - Requires 3.3.1.
  - Success: evaluation data answers whether Cabochon's continuity claim holds.
- [x] 3.3.3. Record the proving-ground outcome and scope decision.
  - [ADR 0019](adrs/adr-0019-keep-formula-scope.md) retains the narrow
    exercise after the [desktop comparison](knowledge-workflows.md#desktop-comparison).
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

- [x] 4.1.1. Validate and refine the live-relationship state machine.
  - Requires 3.3.3.
  - Define current, refreshing, stale, broken, and denied states.
  - Treat recoverability as a transition back to current that preserves the
    last successful result, not as a standalone state.
  - Start from
    [ADR 0005](adrs/adr-0005-expose-live-relationship-state-explicitly.md).
  - Success: every source-change and failure transition refines the accepted
    safety states into one visible result.
- [x] 4.1.2. Model refresh, move, denial, provider crash, and recovery
  sequences.
  - Requires 4.1.1.
  - Success: bounded exploration finds no silent transition from a valid value
    to an invented or unauthorized value.

### 4.2. Deliver formula discovery and live evaluation

This step answers whether selector-based applicability can produce a useful
point-of-use tool across object types. See `cabochon-design.md` §§7.2-7.4, 8.7,
and 9.3.

- [x] 4.2.1. Define addressable scalar and currency selector contracts.
  - Requires 4.1.1.
  - Apply the contracts to currency objects, dataframe cells, note entities,
    and diagram elements.
- [x] 4.2.2. Implement contextual tool queries and formula-tool presentation.
  - Requires 4.2.1.
  - Success: compatible selections expose the formula tool without a global
    services menu; incompatible selections do not.
- [x] 4.2.3. Implement live formula evaluation through capability-checked
  transactions.
  - Requires 4.1.2 and 4.2.2.
  - Success: source updates follow the accepted state machine and denied reads
    reveal no value.
- [x] 4.2.4. Add end-to-end capability, failure, and application-switching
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

## 7. Build and change live objects across languages

Idea: if developers can inspect a running object, change its behaviour and
switch to Rust while keeping its identity, a small first exercise can lead to
an independently distributed tool. Failure to preserve references, authority or
a usable first result limits the track to the last proven step.

This is a parallel hosted track. Steps 7.1–7.3 can run alongside phase 5 using
local, trusted fixtures. No task requires a compositor. Steps 7.6–7.8 are
experiments. Distribution can proceed independently of compiler work.
References below use
[Protocol](object-protocol-design.md), [Workbench](developer-workbench-design.md)
and [Toolkit](language-toolkit-design.md). All three are drafts.
[ADR 0020](adrs/adr-0020-bind-behaviour-through-object-protocols.md) is
proposed.

### 7.1. Inspect and invoke a Rust object

Can a generic client use an unfamiliar amount without importing its provider?
This determines the minimum protocol needed by the workspace.

- [ ] 7.1.1. Describe the Rust currency object through the existing registry.
  - Requires 1.2.1 and 2.2.1. See Protocol §§1–2.
  - Enumerate typed methods in stable order without reading the amount,
    executing a getter or issuing a grant.
- [ ] 7.1.2. Bind an authorized call to its registered adapter.
  - Requires 7.1.1. See Protocol §3.
  - Read the amount and replace it through descriptors alone. Malformed
    arguments and withheld grants must leave the handler unentered.
- [ ] 7.1.3. Open the selected placement in a generic object browser.
  - Requires 7.1.2 and 3.1.2. See Workbench §2.
  - Navigate from placement to receiver, revision and definition and back.
    Handle missing source, cycles and revocation without leaking content.

### 7.2. Evaluate a selection in a workspace document

Can an author try an edit without changing the project? Use the answer to
define the boundary between interactive evaluation and publication.

- [ ] 7.2.1. Save an executable document with a typed selector cell.
  - Requires 7.1.3 and 4.2.2. See Workbench §3.
  - Display GBP 12.50 on explicit evaluation. Reopen and transfer the
    document without executing the cell or carrying grants.
- [ ] 7.2.2. Preview an amount edit and apply it as a fresh transaction.
  - Requires 7.2.1 and 4.2.3. See Workbench §3 and Protocol §3.
  - Discard leaves the old amount intact. Apply produces EUR 18.00 once.
    Reject a changed head, expired authority or altered proposal.
- [ ] 7.2.3. Cancel and rerun a cell against a different selection.
  - Requires 7.2.2. See Workbench §§3 and 6.
  - Deliver replies out of order. Only the latest authorized result can
    appear on screen or in the accessibility tree.

### 7.3. Author an executable provider without Rust

Does adding method bodies solve a problem the compact declaration cannot
express? Keep the experiment isolated until it demonstrates that benefit.

- [ ] 7.3.1. Load a trusted Rhai module from the experimental workspace.
  - Requires 1.3.4 and 7.2.1. See Toolkit §§1–2.
  - Reject conflicting traits and missing methods with source locations.
    Opening a project alone must never load executable code.
- [ ] 7.3.2. Author an exact conversion method and run it on the selection.
  - Requires 7.3.1 and 7.2.3. See Toolkit §§2 and 7.
  - Exercise two rates, fractional results and overflow. A changed method
    must change the preview without recompiling the host.
- [ ] 7.3.3. Compose a Rust read and an interpreted edit on one receiver.
  - Requires 7.3.2 and 2.2.3. See Toolkit §2 and Protocol §3.
  - Preserve the fixture extension and placement after a cross-language
    edit. Reject recursive sends that exceed the original call budget.
- [ ] 7.3.4. Generate a typed Rust adapter for repeated binding patterns.
  - Requires 7.3.3 and 3.2.1. See Toolkit §2.1.
  - Compare manual adapters for currency and a frame cell first. Retain
    manual code if generation cannot remove duplication. Reject incompatible
    signatures and compare registered methods and effects.

### 7.4. Replace behaviour while the document stays open

Can a developer switch implementations without replacing an object or letting
an obsolete method publish? This gates live installation.

- [ ] 7.4.1. Stage a compatible candidate and show its affected bindings.
  - Requires 7.3.3. See Protocol §§4–5.
  - A failed example or incompatible schema keeps the old route callable.
- [ ] 7.4.2. Order activation against concurrent object publication.
  - Requires 7.4.1 and 1.2.2. See Protocol §§4 and 6.
  - Explore competing activations and a pending write in Stateright.
    Demonstrate that an obsolete grant cannot publish after cutover.
- [ ] 7.4.3. Recover and roll back a live implementation.
  - Requires 7.4.2 and 5.1.1. See Protocol §4.
  - Terminate the host on each side of the decision. Recover the selected
    digest or report it unavailable. Rollback must issue a fresh generation.
- [ ] 7.4.4. Rehearse a schema migration against a disposable project.
  - Requires 7.4.3. See Protocol §5.
  - Preserve unknown fields and links. An invalid member aborts the entire
    set. Refuse a rollback that would discard later edits.
- [ ] 7.4.5. Decide whether to adopt the binding boundary in ADR 0020.
  - Requires 7.4.3 and 7.3.4. See Protocol §6.
  - Record the replacement, recovery and conformance evidence. A rejection
    keeps executable bindings experimental and blocks product activation.

### 7.5. Build the converter in one workbench

Can an author complete the teaching example without an external editor or
compiler? Use observed friction to choose the next language experiment.

- [ ] 7.5.1. Navigate from a live control to source, examples and diagnostics.
  - Requires 7.1.3 and 7.3.2. See Workbench §§2 and 4.
  - Preserve the selected receiver and return focus across a failed edit.
- [ ] 7.5.2. Preview a resource-defined converter window.
  - Requires 7.5.1 and 1.0.2. See Workbench §4.
  - Bind a field, Save and two views. A broken localization or shortcut
    keeps the previous preview usable.
- [ ] 7.5.3. Explain a write in a transaction timeline.
  - Requires 7.2.2 and 7.5.1. See Workbench §5.
  - Distinguish a refusal, private preparation, commit and lost reply
    without displaying denied arguments.
- [ ] 7.5.4. Pause and step through an interpreted method.
  - Requires 7.5.3 and 7.4.3. See Workbench §5.
  - Reject resume after expiry and unbind obsolete breakpoints. Closing
    the debugger cannot leave an undecided write active.
- [ ] 7.5.5. Exercise the complete converter and Rust handover.
  - Requires 7.5.2, 7.5.4 and acceptance in 7.4.5. See Workbench §§1 and 6.
  - Start with a blank project. Verify keyboard and accessible journeys,
    replace the method, reopen the original placement and compare identity.
    Record unaided completion separately from scripted evidence.

### 7.6. Compare independent language frontends

Does another executable frontend improve method authoring enough to support it?
A second surface spelling alone cannot answer this question.

- [ ] 7.6.1. Prototype message sends and lexical blocks in an independent
  interpreter.
  - Requires 7.5.5. See Toolkit §3.
  - Run the same method with Smalltalk-like and familiar brace syntax.
    Preserve byte spans through diagnostics in both trials.
- [ ] 7.6.2. Compose traits and check optional annotations at method boundaries.
  - Requires 7.6.1. See Toolkit §3.
  - Resolve an explicit alias and reject conflicting methods, implicit
    authority and incompatible exports.
- [ ] 7.6.3. Match tagged failures and suspend an asynchronous send.
  - Requires 7.6.2. See Toolkit §3 and Protocol §3.
  - Reject incomplete matches and prevent a captured block from restoring
    revoked access after suspension.
- [ ] 7.6.4. Decide which executable paths warrant continued support.
  - Requires 7.6.3. See Toolkit §§1 and 3 and Workbench §6.
  - Compare error repair and handover with Rhai, compact and Rust. Record
    whether Objective Rust merits an executable trial. Defer 7.7 without
    two independently executable frontends.

### 7.7. Reuse language implementation machinery

Can a third language reuse the implementation without adding special cases to
object dispatch? Extract only the common behaviour the trials demonstrate.

- [ ] 7.7.1. Lower a checked conversion and a message send into a shared
  intermediate representation.
  - Requires positive reuse evidence in 7.6.4. See Toolkit §4.
  - Preserve source locations, branch types, capture scope and effect order.
    Reject an invalid unit before execution.
- [ ] 7.7.2. Execute verified units with a reference interpreter.
  - Requires 7.7.1. See Toolkit §§4 and 7.
  - Compare observable sends, values, failures and receipts with independent
    execution. Detect a getter that bypasses authorization.
- [ ] 7.7.3. Adapt a restricted formula language as a reuse experiment.
  - Requires 7.7.2 and 4.2.4. See Toolkit §4.
  - Keep the production grammar and broker unchanged. Document which
    interfaces can remain internal and which a new frontend needs.

### 7.8. Decide whether compiled execution earns its cost

Does compilation improve a measured workload while retaining live editing,
diagnostics and authority? A negative result ends this optional workstream.

- [ ] 7.8.1. Establish interpreter costs and a decision threshold.
  - Requires 7.7.2. See Toolkit §5.
  - Separate startup, edit latency, batch time, memory, host calls and queue
    delay. Select a workload and threshold before comparing backends.
- [ ] 7.8.2. Compare a WebAssembly component and a trusted native backend
  on the selected conversion.
  - Requires a measured need in 7.8.1. See Toolkit §§5 and 7.
  - Check arithmetic against an independent model and compare observable
    effects under denial and cancellation. Retain interpretation on failure.
- [ ] 7.8.3. Compile in the background and invalidate obsolete results.
  - Requires a qualifying backend in 7.8.2. See Toolkit §5.
  - Exercise rapid edits, policy changes, corrupt entries and interrupted
    publication. Never replay a mutation on fallback.

### 7.9. Install an independently authored provider

Can a person install, update and remove a tool on an existing desktop without
granting ambient access or losing document content? This path can use an
interpreted implementation throughout.

- [ ] 7.9.1. Specify the bundle manifest, trust policy and versioned interface.
  - Requires 7.4.5 acceptance, 7.5.5 and 5.1.2. See Toolkit §6.
  - Record an ADR covering provenance, compatibility and revocation.
    Inspect metadata without loading code.
- [ ] 7.9.2. Run a provider in an isolated, resource-limited worker.
  - Requires 7.9.1. See Toolkit §§2.2–2.3.
  - Bound nested calls, memory, queues and cleanup. Reject undeclared imports
    and surface worker death without losing a committed receipt.
- [ ] 7.9.3. Install, update and remove one independently packaged tool.
  - Requires 7.9.2, 7.4.4 and 5.1.3. See Toolkit §6.
  - Use a supported implementation. An experimental language requires
    a separate support decision before distribution.
  - Keep installation separate from activation. Restore the last compatible
    implementation on explicit rollback and preserve opaque objects on removal.
- [ ] 7.9.4. Qualify provider distribution across hosted environments.
  - Requires 7.9.3 and 5.1.4. See Toolkit §7.
  - Cover upgrade, revocation and in-flight writes together on both desktop
    families. Record supported combinations and explicit exclusions.
