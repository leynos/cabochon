# Cabochon technical design

- **Status:** Draft
- **Audience:** Implementers, reviewers, and application developers
- **Scope:** GEM-inspired application, graphics, and document substrate with a
  hosted proving ground
- **Companion documents:** `docs/terms-of-reference.md`, `docs/context.md`,
  `docs/roadmap.md`, the ADRs indexed in `docs/contents.md`, and
  `references/cabochon-white-paper.md`
- **Last substantive revision:** 2026-07-25
- **Version:** 0.2

## 1. Design context

Cabochon's centre of gravity is the compact application environment inherited
from the Graphics Environment Manager (GEM): Clerestory for interaction,
Lapidary for device-independent graphics, Burin for rendering, and Escutcheon
for resources. Enfilade extends that substrate with semantic identity,
selectors, capabilities, and live relationships; it does not replace the
application and graphics model.

Hosted mode defers ownership of the desktop shell. It does not defer the
Cabochon application model. A hosted Cabochon application still exercises
Clerestory, Lapidary, Burin, and Escutcheon as production contracts.

Cabochon must prove its document-centred model before asking anyone to replace
a desktop environment. The initial system therefore runs as an application
runtime inside GNOME or KDE Plasma. A later Cabochon desktop can reuse the same
runtime contracts and add shell integration.

Wayland assigns rendering to clients and composition to the compositor; it does
not provide a widget or document model.[^1] XDG Desktop Portal provides secure,
defined host interactions for sandboxed applications.[^2] These boundaries make
the runtime-first split viable: Cabochon can own semantic objects and tools
without owning the display session.

The first user surface is a personal knowledge workspace containing notes,
dataframes, Mermaid diagrams, and bitmap images. The first developer exercise
creates a currency object, gives it multiple presentations, and inserts it into
a document. Both slices test the same claim: semantic identity and applicable
tools survive application boundaries. Obsidian provides the adjacent plugin-led
knowledge-workspace baseline,[^3] while Étoilé's LanguageKit provides prior art
for multiple languages sharing an object model.[^4]

## 2. Goals and non-goals

### 2.1. Goals

- Run Cabochon applications under GNOME and KDE Plasma without controlling the
  host shell.
- Establish Clerestory, Lapidary, Burin, and Escutcheon as production contracts
  in hosted mode, even while Mullion remains deferred.
- Render at least one document presentation through the same Lapidary scene
  contract to interactive display, PDF export, thumbnail, and print-oriented
  output.
- Define the minimum standard Cabochon application furniture: window, menu,
  command surface, inspector, file open and save affordances, print and export
  affordances, keyboard traversal, and accessibility roles.
- Give every persisted semantic object a stable identity independent of its
  presentation or containing application.
- Discover tools from the active object's selectors, semantic type, and
  capabilities, then present them at the point of use.
- Preserve rich embeds across Cabochon applications without flattening their
  semantics.
- Support direct Rust development and at least one more accessible authoring
  path over compatible object contracts.
- Make mutations capability checked, transactional, undoable, and auditable.
- Keep semantic object contracts independent of the graphics model without
  allowing providers to bypass the graphics model.
- Keep the runtime boundaries reusable by a future Cabochon desktop session.

### 2.2. Non-goals

- Replacing Obsidian in the initial release.
- Teaching foundational programming concepts.
- Providing organization-only policy, fleet, or compliance controls.
- Supporting document types beyond notes, dataframes, Mermaid diagrams, and
  bitmap images in the initial proving ground.
- Selecting the final compositor, GPU renderer implementation, or accessible
  dynamic language in this document. The Clerestory application contract,
  Lapidary scene contract, Burin output contract, and Escutcheon resource
  contract are in scope as architectural boundaries.
- Giving arbitrary tools ambient access to project data.

## 3. GEM-derived invariants

Cabochon is not only a semantic object environment. It is an application and
graphics environment with the following invariants:

1. Applications interact with the desktop through Clerestory, not directly
   through arbitrary host UI conventions.
2. Applications express drawings through Lapidary scenes, not through
   object-provider-specific rendering APIs.
3. Burin renders the same Lapidary intent to interactive surfaces, PDF, raster
   images, thumbnails, clipboard formats, and printer-bound output where
   supported.
4. Escutcheon owns declarative UI resources: menus, dialogs, icons, strings,
   shortcuts, command metadata, and accessibility annotations.
5. Enfilade may identify objects, discover tools, authorize selectors, and
   coordinate transactions, but it must not become the drawing model, widget
   toolkit, or layout engine.
6. Hosted mode may adapt Cabochon windows to GNOME or KDE Plasma, but Cabochon
   applications must still use the Cabochon application contract.
7. A Cabochon document must remain useful without live object automation: it
   should still render, print, export, reopen, and diagnose unavailable content.

These invariants preserve the historical GEM separation between the application
environment and device-independent graphics. Enfilade enriches the substrate;
the substrate does not dissolve into the object graph.

## 4. Design intent

Cabochon separates identity, behaviour, and presentation. Enfilade owns object
identity and semantic relationships. Providers declare typed selectors. The
runtime discovers applicable tools and checks capabilities. Applications render
presentations and submit mutations through transactions. No application owns a
semantic type merely because it first displayed it.

The design is hexagonal at the runtime boundary. Domain contracts do not depend
on a compositor, host desktop, storage engine, renderer, or authoring language.
Adapters connect those systems. This constraint prevents the hosted runtime
from becoming a temporary implementation that the full desktop later discards.

## 5. Actors and trust boundaries

| Actor                | Trust position            | Allowed responsibility                                                                      |
| -------------------- | ------------------------- | ------------------------------------------------------------------------------------------- |
| User                 | Authority source          | Grants capabilities, invokes tools, and approves sensitive mutations.                       |
| Cabochon application | Partially trusted client  | Presents objects and requests selector invocations through the runtime.                     |
| Tool provider        | Untrusted until granted   | Declares selectors and executes only with explicit capabilities.                            |
| Cabochon runtime     | Trusted session service   | Resolves identity, checks capabilities, coordinates transactions, and records audit events. |
| Host desktop         | External trusted platform | Owns windows, input, notifications, and portal presentation in hosted mode.                 |
| Portal backend       | External policy boundary  | Mediates access to files, capture, secrets, printing, and other host resources.             |
| Document content     | Untrusted input           | May contain malformed data, unknown object types, or references to unavailable sources.     |

*Table 1: Actors and trust positions.*

The runtime never treats process identity as authority to read or mutate every
object in the user's session. A selector invocation carries an object
reference, a declared selector, and capabilities scoped to the requested
operation. The runtime rejects missing, expired, or incompatible grants before
dispatch.

## 6. Architecture

The following diagram shows the two-plane topology. Cabochon applications live
on the GEM-inspired substrate — Clerestory's Application Environment Services
(AES) analogue and Lapidary's Virtual Device Interface (VDI) analogue — while
Enfilade coordinates the semantic layer beneath. The future shell uses the same
contracts rather than introducing a second object system.

For screen readers: The following flowchart shows users reaching Cabochon
applications through a host desktop now and a future Mullion shell later.
Applications sit on a GEM-inspired substrate in which Clerestory drives
Escutcheon resources and Lapidary scenes, Lapidary feeds the Burin renderer,
and Burin produces Wayland, PDF, print, thumbnail, and clipboard output.
Applications, Clerestory, and Lapidary also connect to a semantic coordination
layer in which Enfilade reaches the capability broker, transaction coordinator,
and tool registry. Enfilade reaches external storage and portal adapters only
through domain-owned storage and host-resource ports.

```mermaid
flowchart TB
    User[User]
    Host[GNOME or KDE Plasma]
    Mullion["Future cabochon-mullion shell"]
    Apps[Cabochon applications]

    subgraph GEM["GEM-inspired application and graphics substrate"]
        Clerestory["cabochon-clerestory<br>AES: windows, menus, widgets, commands"]
        Desktop["cabochon-clerestory-hosted<br>native input and presentation"]
        Escutcheon["cabochon-escutcheon<br>resources"]
        Lapidary["cabochon-lapidary<br>VDI: scenes, text, paths, surfaces"]
        Burin["cabochon-burin<br>rendering: Wayland, PDF, raster, print"]
    end

    subgraph Semantic["Semantic coordination layer"]
        Enfilade["cabochon-enfilade<br>object graph"]
        Capabilities[Capability broker]
        Transactions[Transaction coordinator]
        Tools[Tool registry]
        StoragePort[Storage port]
        PortalPort[Host-resource port]
    end

    Store[Object and document storage adapter]
    Portals["cabochon-portal and XDG portals"]
    Outputs["Wayland buffers, PDF, CUPS, thumbnails, clipboard"]

    User --> Host
    User -. later .-> Mullion
    Host --> Apps
    Mullion --> Apps

    Apps --> Desktop
    Desktop --> Clerestory
    Desktop --> Burin
    Apps --> Clerestory
    Clerestory --> Escutcheon
    Clerestory --> Lapidary
    Lapidary --> Burin
    Burin --> Outputs

    Apps --> Enfilade
    Apps --> Bridge[Object presentation adapters]
    Bridge --> Enfilade
    Bridge --> Clerestory
    Bridge --> Lapidary

    Enfilade --> Capabilities
    Enfilade --> Transactions
    Enfilade --> Tools
    Enfilade --> StoragePort
    Enfilade --> PortalPort
    StoragePort --> Store
    PortalPort --> Portals
```

*Figure 1: Cabochon applications live on the GEM substrate; Enfilade enriches
them. Hosted and full-desktop modes share the same contracts.*

The runtime is a per-user session service. Applications may start it on demand
through the host's service activation mechanism. The runtime owns no top-level
windows in hosted mode. Applications use normal Wayland surfaces and host
desktop conventions. A future Cabochon shell becomes another runtime client
with compositor-specific adapters.

## 7. Domain model

### 7.1. Object identity and presentation

`ObjectId` names one semantic object for its durable lifetime. A presentation
names a view of that object for an intent, such as editing, embedding,
accessibility extraction, printing, or export. Converting a presentation never
creates a new semantic object unless the user explicitly duplicates or derives
one.

[ADR 0014](adrs/adr-0014-separate-object-identity-from-presentation.md) defines
lifetime, revision ancestry, collision and restoration policy, copying and
derivation. Each placement records a source and presentation definition
independently. Changing one placement revises its container. Undo publishes a
fresh revision so an obsolete edit cannot become valid again.

The core conceptual contracts are:

```rust,no_run
pub struct ObjectRef {
    pub id: ObjectId,
    pub revision: Revision,
    pub capabilities: CapabilitySet,
}

pub trait ObjectProvider {
    fn describe(&self, object: &ObjectRef) -> Result<ObjectDescriptor, ObjectError>;
    fn invoke(&self, request: Invocation) -> Result<InvocationResult, ObjectError>;
}

pub struct Invocation {
    pub target: ObjectRef,
    pub selector: SelectorId,
    pub arguments: ValueMap,
    pub transaction: Option<TransactionId>,
}
```

These signatures define responsibilities, not an accepted Rust API. The final
wire and language bindings require ADRs. The runtime resolves the selector's
mutability classification before provider dispatch. When the selector mutates,
`transaction` must contain a valid transaction identifier; the runtime rejects
a missing, unknown, or inactive transaction without invoking the provider.
Read-only selectors may omit the field. This validation belongs to the runtime
dispatch boundary even when a future binding uses separate query and mutation
request types to make the requirement structural.

Provider authors exercise this boundary through the
[contract kit](../crates/cabochon-provider-testkit/src/lib.rs). A test driver
maps public discovery, query, export and mutation operations to an independent
fixture. Only identity and revision types come from Enfilade. The adapter
controls interruption points and counts actual mutation handler entries. This
keeps runtime internals out of provider tests and permits different descriptor
and value representations for each binding.

A presentation is a boundary object. Enfilade may resolve which presentation
applies to an object and intent, but Clerestory, Lapidary, and Burin define how
that presentation becomes an interactive view, geometric scene, exported
document, print job, clipboard geometry, or accessibility geometry.

A provider must not smuggle toolkit-specific or renderer-specific state through
object descriptors. Geometry, drawing, text, and output intent belong to
Lapidary. Commands, focus, menus, dialogs, and interaction affordances belong
to Clerestory.

### 7.2. Selectors and tools

A selector declaration contains a stable identifier, typed arguments, result
shape, mutability classification, required capabilities, and presentation
metadata. A tool groups one or more selector invocations into a user-facing
capability. Applicability is a query over declarations, not a menu assembled by
application name.

For example, a formula tool can advertise that it accepts any object exposing
numeric or currency-valued selectors. A document application asks the runtime
for tools applicable to the selection. The runtime returns only tools whose
requirements match and whose providers are available. The application places
those tools next to the selection or in its normal contextual command surface.

### 7.3. Embeds and live relationships

An embed stores an `ObjectId`, presentation intent, layout parameters, and an
optional live relationship. It does not store a rendered screenshot as the
source of truth. Cached renderings may accelerate display, but the object
reference remains authoritative.

A live relationship records its source objects, selector, arguments, last
successful source revisions, and last successful result. ADR 0005 establishes
current, refreshing, stale, broken, and denied safety states. Refresh triggers,
retry timing, source-move resolution, and the detailed transition matrix remain
unresolved. Implementations must expose state explicitly and must never replace
the last successful value with silent corruption.

### 7.4. Transactions and undo

Every mutating selector executes inside a transaction. A transaction records
the target revisions it read, the capabilities it used, its mutation set, and
the inverse or compensating operation required for undo. Commit succeeds only
when the target revisions still match or the provider performs a declared,
deterministic merge.

The runtime groups cross-object mutations into one transaction where every
provider supports prepare and commit. Otherwise it rejects the operation before
mutation. Partial success without a visible recovery state is forbidden.

[ADR 0015](adrs/adr-0015-publish-one-transaction-decision.md) defines the
publication point and recovery state machine. The runtime owns the decision and
the complete read set. Providers stage immutable candidates. All readers
resolve a single decision snapshot through the coordinator until every
committed candidate has been materialized. The runtime recovery model exercises
that contract independently of the storage adapter.

## 8. Cabochon component responsibilities

### Workspace ownership

Application and renderer crates may consume `cabochon-lapidary` for checked
physical coordinates and scene geometry. Only Lapidary owns unit conversion and
fixed-point rounding. It has no host, provider or renderer dependency. One inch
is 914,400 English Metric Units (EMU), so a 96 dpi reference pixel is exactly
9,525 EMU. The inclusive magnitude limit of 2 to the power 47 leaves space for
intermediate arithmetic. Reject inexact input before layout. See proposed
[ADR 0009](adrs/adr-0009-use-integer-geometry-and-fixed-point-transforms.md).

Lapidary's geometry module owns half-open rectangles and affine transforms.
Scene authors, hit testing and output adapters use the same checked operations.
Each output axis accumulates both 16.16 products before flooring once. The
translation is an integer. Bounds cover the four inclusive lattice corners,
including the off-diagonal pair needed for mixed-sign coefficients. A maximum
that cannot be advanced to an exclusive edge is a geometry error. Output
adapters cannot clamp it silently.

Integration tests may use `cabochon-substrate-testkit` for shared scenes and
oracles. Unit tests exercise their own crate directly to avoid cyclic test
dependencies. Production and build dependencies must exclude the testkit.

### 8.1. Clerestory application environment

Clerestory owns the Cabochon application contract: windows, menus, dialogs,
command routing, focus, keyboard traversal, drag-and-drop, clipboard
integration, standard panels, accessibility roles, and host-shell adaptation.
It presents Enfilade-discovered tools through normal application surfaces, but
tool discovery does not define the UI model.

In hosted mode, Clerestory maps Cabochon application surfaces onto the host
desktop. In a future full desktop, it maps them onto Mullion. The application
contract must remain the same across both modes.

The hosted entry point binds one declared resource window to a native event
loop. The application retains its session. The host owns the display,
accessibility adapter and input method until close. Interactive rendering
retains a Burin surface across updates. Each native buffer receives all
committed pixels because a swapchain may supply a buffer of a different age.
Clerestory and Lapidary remain independent of the object model. Applications
compose their own adapters when binding an object to a control or scene.

### 8.2. Escutcheon resource system

[Escutcheon version 1](escutcheon-v1.md) reserves `dialog.ok`, `dialog.cancel`
and `window.close` for the shell. The compiled bundle owns localized messages,
validated icon contours and the command catalogue.

Escutcheon compiles declarative resources for Clerestory applications: menus,
dialogs, icons, strings, accelerators, command metadata, inspector layouts, and
accessibility annotations. Resources are textual, versionable, localizable, and
testable.

Cabochon applications must be able to define useful UI without writing
rendering code or object-graph plumbing for ordinary desktop furniture.

### 8.3. Lapidary virtual device interface

Lapidary owns Cabochon's device-independent graphics model. Applications and
presentation providers describe paths, text runs, images, clipping, transforms,
layers, hit regions, annotations, colour intent, page geometry, and output
intent through Lapidary scenes. Lapidary is the modern analogue of GEM's VDI,
as Clerestory is of its AES.

Lapidary is not Enfilade. An object may choose or provide a presentation, but
the presentation must cross into the graphics world through a Lapidary contract
when Cabochon renders, prints, exports, thumbnails, or exposes geometry for
accessibility.

The Lapidary scene module owns the retained tree and structural validation.
Each scene has its own node, layer and image identifiers. An embedding has a
distinct node identifier in its parent even when several placements share the
same source. Its opaque origin carries at most 64 bytes of provenance and
confers no authority. Hidden layers undergo the same checks as visible layers.

Validation charges each placement to a single budget so sharing a subtree
cannot disguise the cost of expanding it. The limits are 16 group levels
(including embedded roots), 65,536 nodes, layer and image declarations and path
segments combined, and 16 MiB of strings and encoded raster data. These limits
bound structural work before rendering. Burin must separately check PNG
decoding, pixel dimensions and the declared SHA-256 digest before use.

The private Lapidary document adapter owns Serde, JSON and base64. Its
[version 1 records](lapidary-scene-document-v1.md) preserve integer coordinates
and resource declarations. Version dispatch precedes payload conversion.
Validation runs before encoding and after import. The public API exposes domain
errors and keeps JSON values and decoder diagnostics private. Decode placement
tuples with private functions. A trait implementation on a domain type can
expose those private tuple elements in generated documentation.

Lapidary subtracts the physical origin before scaling. Display coordinates
retain a whole pixel and a non-negative remainder over 1,143,000 (9,525 EMU per
reference pixel times 120 scale steps). Splitting the displacement before
multiplication keeps the whole and fractional products in signed 64-bit
integers across all positive 32-bit scales. Inverse mapping floors to EMU and
returns a range error for a pointer outside the scene domain.

Damage snaps minimum edges down and maximum edges up. A caller that needs
antialiasing coverage adds the separate one-pixel margin. Renderer coordinates
floor directly to 1/256 pixel or 1/256 point with a signed 128-bit
intermediate. Both conversions reject quantized magnitudes at or above 2^24.
Page output uses 12,700 EMU per point regardless of display scale.

Lapidary owns the `TextLayout` contract. Its caller supplies the adapter once
per resolution. Glyph positions and ink are baseline-relative physical
coordinates. Each glyph refers to a face in the adapter's local namespace and a
UTF-8 byte offset. A resolved scene retains the bytes and collection index for
each used face. Output adapters must use those faces and positions. Empty text
contributes a caret at the origin and no ink. The test kit owns a deterministic
one-cell-per-grapheme adapter for geometry tests. Real shaping and font
selection belong to Burin.

Lapidary resolution owns the ordered paint list and hit list. Nested transforms
compose in parent order with checked 16.16 coefficients. Hit contours use a
shared budget of 262,144 vertices. Integer subdivision stops when control
points differ from the chord's corresponding points by at most 16 EMU on each
axis. At depth 24 a curve still outside tolerance fails. Clip rectangles become
polygons after mapping. The resolved scene retains group spans and namespaced
node paths for accessibility and hit delivery. Output adapters reuse these
lists. No adapter repeats layout or resolves object identity.

### 8.4. Burin renderer

Burin turns Lapidary scenes into concrete output: Wayland buffers, software
fallbacks, PDF, SVG where appropriate, raster images, thumbnails, clipboard
formats, and CUPS-bound print output. Rendering failure must never corrupt
object identity or silently flatten semantic content.

Burin owns the software raster context under `backend::vello`. Only this
adapter may select a SIMD dispatch level or handle Vello pixels. It selects the
scalar fallback through the `fearless_simd` feature `force_support_fallback`
with zero worker threads. This makes workstation tests independent of runtime
CPU detection. The separate data-only `cabochon-fonts` crate supplies static,
licensed subsets to callers for explicit registration. It performs no discovery
or shaping.

Burin's `text` adapter uses Parley and Fontique without system font access. An
injected family list defines fallback order. The preferred family moves to the
front when registered. Before shaping, the adapter checks whole extended
graphemes with `unicode-segmentation` and Skrifa's character maps. Skrifa also
supplies glyph bounds for invalidation. Both readers already participate in the
workspace dependency graph. Only the text adapter may consume these font types.
The private `float_boundary` module rounds to physical units and rejects
non-finite or out-of-range coordinates.

[ADR 0011](adrs/adr-0011-replay-one-resolved-scene.md) proposes shared playback
across output targets. A Burin `Workstation` reads an immutable resolved scene
and publishes its output only after every visible operation succeeds. Raster
and thumbnail workstations share the Vello playback path. The private image
module first checks the PNG dimensions against the scene and charges the full
decoded area against a per-frame pixel budget. Only the device adapter handles
premultiplied pixels. Callers receive PNG bytes or a typed failure.

The interactive surface owns its last successful scene and mapping. It unions
caller-supplied damage with Lapidary's computed change, snaps and dilates each
region, then applies a device-space clip. A private frame sink prepares
disjoint row spans before writing to the displayed buffer. Its report describes
every committed span. A failed preparation leaves both the scene and the
displayed pixels unchanged.

Burin's semantic workstations preserve Lapidary placement paths. The
accessibility adapter keeps the ordered tree. The hit adapter retains region
identifiers and clips alongside a viewport pick buffer. The clipboard adapter
pairs the exact media rectangle with its PNG preview. Their private `wire`
module owns versioned JSON and charges serialized bytes through `bytebudget`.
Hosts choose which payloads to publish.

Burin wraps each public projection in one synchronous trace span. Its private
observation module owns fixed metric labels and uses Monotony for elapsed time.
The application installs any recorder and subscriber. `render_with_fallback`
returns an independent diagnostic page and the original error on failure.
Callers retain the source and decide whether to display the diagnostic. No
automatic retry occurs.

### 8.5. Enfilade object graph

Enfilade resolves object identifiers, revisions, selectors, semantic links, and
provider locations. It owns graph integrity, not object-specific business
logic. Providers validate their own values and mutations.

Enfilade persists unknown object descriptors and relationships without
discarding them. An unavailable provider makes an object opaque but does not
erase its identity or links. This rule permits documents to survive temporary
tool removal and future schema evolution.

The `cabochon-enfilade` crate owns semantic identifiers and history. Runtime
code supplies non-zero 128-bit object and revision tokens. Storage adapters use
the shared byte-preserving token conversion. Neither token provides an
ordering. Provider identifiers use bounded ASCII names, separate from
user-facing labels. The graph retains exact bytes, including unknown provider
fields, without interpreting them.

Only the runtime coordinator publishes batches into its private history.
Enfilade checks all expected heads, token freshness and the one-change-per-
object rule before replacing any head. Creation requires an unused identity.
Deletion publishes a tombstone. Restoration requires the current head and a
live ancestor belonging to the same object. It publishes a fresh token even for
undo. This in-memory transition provides no durable commit by itself. Storage
and provider recovery remain coordinator responsibilities.

### 8.6. Capability broker

The capability broker issues narrow grants after user intent or a trusted
policy decision. Grants identify subject, target scope, selectors, access mode,
and expiry. Unbounded paths, raw user input, and document titles never become
authorization labels.

Host-resource access crosses XDG portals where a suitable portal exists. The
runtime does not bypass the host merely because the user has installed
Cabochon.[^2]

The trusted `cabochon-runtime` session owns a broker and its transaction table.
The host authenticates subjects, binds each target to the provider resolved
from Enfilade and issues grants only on a trusted policy path. Clients cannot
register objects or start transactions through discovery. A grant is an opaque
in-process handle for one subject, object, provider, selector and access mode.
It expires at the specified monotonic instant. One delegation may change
subject, shorten the lifetime and reduce write access to read access.
Revocation of the parent also disables that child. A different session cannot
accept a handle.

Dispatch records an audit decision before calling the provider. The event
contains subject, object, provider, selector, optional transaction and a
bounded decision code. Audit storage belongs to the session service. The broker
has no payload or path fields in its events. Discovery and dispatch share
declarations. Only the broker dispatch path checks grants and active
transactions. The transaction table here records liveness and ownership. The
coordinator remains responsible for atomic publication and recovery.

### 8.7. Tool registry

The tool registry indexes selector declarations and availability. It answers
applicability queries using semantic contracts and capability requirements.
Registration does not grant access. Discovery and authority remain separate.

The runtime collects linked declarations with `inventory`. Provider and
selector together identify a declaration. Reject duplicates at startup instead
of choosing a winner from link order. Discovery filters unavailable providers
and returns selectors in identifier order. A selector declares its input and
result kind and whether it requires mutation authority.

### 8.8. Transaction coordinator

The coordinator provides optimistic revision checks, prepare/commit for
multi-object mutations, undo metadata, and an audit record. Providers that
cannot participate in atomic multi-object transactions may expose read-only
selectors or single-object mutations only.

Before dispatch, the coordinator validates that a mutating selector names an
active transaction. A request without one fails before provider code runs or
state changes. The provider then receives only a transaction-bound mutation.

### 8.9. Presentation broker

The presentation broker chooses a provider for an object and intent, then
returns a presentation contract to the requesting application. Rendering
adapters may target interactive Wayland content, accessibility trees, PDF, SVG,
raster images, thumbnails, clipboard geometry, or printing. Every target
consumes the same device-independent Lapidary scene and Burin output contracts.
Screen rendering is one intent, not the object model's centre of gravity.

### 8.10. Portal adapter

The portal adapter mediates host-resource access — file selection, capture,
secrets, notifications, and printing — through XDG Desktop Portal interfaces
where a suitable portal exists.[^2] Clerestory may initiate a request or
explain why it is needed, but the external portal backend owns and presents the
authoritative permission prompt. The adapter records resulting grants with the
capability broker, so portal decisions become inspectable capabilities rather
than ambient authority.

## 9. Initial vertical slices

### 9.1. Currency object in a resource-defined Cabochon window

The [currency authoring contract](currency-contract-v1.md) fixes one source,
two presentations and a live placement. Every candidate uses the same example
and compares results against the independent fixture in `tests/fixtures/`.

The authoring experiment binds direct Rust and parsed declarations to the same
broker. Logos identifies tokens and Chumsky checks each complete declaration.
Each candidate supplies selector bindings and presentation definitions. The
test host owns transactions, the journal, placement and grants. Use the
existing provider test kit to check recovery and the shared fixture for
cross-binding comparisons. Keep prototype bindings test-only.

The Rhai candidate composes method maps for the amount and presentation traits.
Only the integration test loads these trusted scripts. It validates linked
names and keeps method handles in the binding. Authorized dispatch passes only
the amount fields to the script. Broker handles, journal records and opaque
extension bytes stay with the host.

The first slice creates a currency object with a base-currency identity, at
least two currency presentations, and a document embed. It must run inside a
Clerestory window whose menu, commands, strings, and basic layout come from
Escutcheon resources.

At least one currency presentation must render through a Lapidary scene and
Burin output path. The slice must produce an interactive view, a thumbnail, and
a PDF-oriented export from the same presentation contract.

This proves object identity, selector declaration, presentation choice,
document insertion, resource-defined UI, and device-independent rendering
without requiring the full knowledge workspace or full desktop shell.

The exercise must work through a developer-facing authoring path that does not
require Rust knowledge. A parallel Rust implementation must demonstrate that
the accessible path does not define a separate object universe.
[ADR 0016](adrs/adr-0016-start-with-compact-currency-declarations.md) selects
compact declarations alongside Rust for this exercise.

### 9.2. Knowledge workspace

The second slice delivers interconnected notes containing dataframe, Mermaid,
and bitmap objects. Each object has a focused editor, but a document can embed
and retain the object across editor boundaries. The slice proves that
applications cooperate through semantic contracts rather than shared process
memory.

The knowledge workspace must export a selected note or note collection through
a page-oriented Lapidary presentation. The export path must support headings,
text, embedded dataframe or diagram presentations, bitmap placement, page
geometry, and a visible diagnostic for unavailable providers.

This requirement does not turn the initial release into a desktop-publishing
package. It ensures the proving ground exercises Cabochon's device-independent
graphics and print and export contracts.

### 9.3. Formula tool

The formula tool calculates over addressable values exposed by document
entities, dataframe cells, or SVG elements. It appears where compatible objects
are selected. This slice proves tool discovery, cross-object references, live
relationships, capability checks, and transaction behaviour.

### 9.4. Proposed live development workbench

The
[developer track](roadmap.md#7-build-and-change-live-objects-across-languages)
extends the currency exercise alongside hosted packaging. The first useful
result is a generic inspector that can invoke an existing Rust method. The full
exercise ends with the same note placement after an author edits behaviour in
the workbench and switches to Rust.

[Proposed ADR 0020](adrs/adr-0020-bind-behaviour-through-object-protocols.md)
keeps binding selection in the trusted host. The
[object protocol](object-protocol-design.md) defines reflection, dispatch and
replacement. The [workbench](developer-workbench-design.md) owns the browser,
workspace documents, resource preview and debugger. The
[language toolkit](language-toolkit-design.md) describes executable binding
experiments and gates for compilation and distribution.

These drafts preserve ADR 0016's compact currency entry path and the separation
between Clerestory and Enfilade. Neither the application substrate nor an
ordinary document viewer needs the language toolkit. Opening a project cannot
authorize code activation.

## 10. Storage and evolution

The object store persists envelopes separately from provider-owned payloads. An
envelope contains identity, type identifier, schema version, revision, selector
metadata digest, links, and payload location. Providers own payload validation
and migration.

Migrations must be monotonic and crash safe. The runtime retains the previous
payload until the provider commits the migrated value. Unknown fields and
unknown object types survive round trips. Documents never delete an embed
because its provider is absent.

Project export must include every owned object envelope, payload, relationship,
and capability-independent presentation hint required to reconstruct the
project. Capability grants and host-specific secrets do not travel with the
export.

## 11. Failure behaviour

| Failure                      | Required behaviour                                                                                           |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------ |
| Tool provider unavailable    | Keep the object and last successful presentation; mark the tool unavailable.                                 |
| Unknown object type          | Preserve identity, payload, and links; present an opaque-object diagnostic.                                  |
| Source revision conflict     | Reject commit or perform a provider-declared deterministic merge.                                            |
| Capability denied or expired | Do not invoke the provider; explain the required access at the point of use.                                 |
| Mutation lacks a transaction | Do not invoke the provider; return a transaction-required diagnostic.                                        |
| Live source unavailable      | Preserve the last successful value and expose the state required by ADR 0005.                                |
| Renderer failure             | Fall back only to a semantically valid alternate presentation; otherwise show a bounded diagnostic.          |
| Runtime restart              | Recover committed objects and transactions; discard uncommitted prepares without exposing partial mutations. |
| Malformed document           | Isolate the invalid object, preserve recoverable siblings, and produce location-aware diagnostics.           |

*Table 2: Required failure behaviour.*

## 12. Security model

Protected assets include document content, object relationships, credentials,
clipboard data, host files, capture streams, and mutation authority. Attackers
may supply malicious documents, tools, providers, or selector arguments.

The security invariants are:

1. Discovery never grants authority.
2. A selector cannot access objects outside the invocation's capability set.
3. A denied invocation performs no mutation.
4. A failed multi-object transaction exposes either the previous committed
   state or an explicit recovery state, never an invented success.
5. Project export excludes capabilities and host secrets.

The runtime records selector identifier, target object, provider, decision,
transaction identifier, and bounded error classification in structured tracing
events. It never records raw document content, credentials, or unbounded paths
as metric labels.

## 13. Verification strategy

The object graph and transaction coordinator carry correctness properties that
example tests cannot cover alone.

- Property-based tests generate object graphs, provider availability changes,
  schema versions, and export/import cycles. The invariant is that every
  reachable object and unknown field survives a round trip with the same
  identity.
- A bounded state-machine model covers prepare, commit, abort, provider crash,
  and runtime restart. The invariant is that no failed transaction exposes a
  partially committed object set.
- Capability tests generate selector, target, expiry, and delegation
  combinations. The invariant is that successful invocation authority is a
  subset of the presented grant.
- Dispatch contract tests pair selector mutability with absent, unknown,
  inactive, and active transaction identifiers. Every mutating case without an
  active transaction must fail before the provider records an invocation.
- End-to-end suites exercise hosted GNOME-like and KDE-like environments, the
  future Cabochon shell adapter, provider absence, and sandboxed versus
  unsandboxed applications. Pairwise coverage is insufficient for capability
  and mutation combinations; high-risk denial, crash, and restart triples need
  explicit cases.

Formal proof is not required for the initial slices. If the transaction model
admits ambiguous recovery states during the bounded-model spike, the design
must narrow the protocol or introduce a proof obligation before implementation
continues.

### 13.1. VDI conformance tests

Lapidary and Burin require contract tests independent of Enfilade.

- Scene round-trip tests preserve paths, text runs, images, clipping,
  transforms, layers, hit regions, colour intent, units, and output intent.
- Output parity tests render the same scene to interactive display,
  PDF-oriented output, raster export, thumbnail, print-oriented output, and
  accessibility and clipboard geometry extraction, and hit-testing output. They
  compare geometry and metadata within declared tolerances, including
  hit-testing geometry against the shared scene's hit regions.
- Property-based tests generate scenes varying paths, text, images, clipping,
  transforms, hit regions, and output intents. They check scene round trips,
  cross-target geometry and text parity within declared tolerances, and damage
  invalidation without stale pixels or redraw outside the declared region.
- Invalidation tests ensure damage regions and clipping never expose stale
  pixels or redraw outside the declared region.
- Text tests cover shaping, bidirectional text, font fallback, grapheme-aware
  caret geometry, and accessibility text extraction.
- Failure tests ensure renderer errors produce bounded diagnostics and never
  mutate object identity, flatten semantic embeds, or silently drop content.

## 14. Observability

The runtime emits structured spans for discovery queries, selector invocation,
capability decisions, transaction phases, provider activation, migrations, and
presentation rendering. Low-cardinality metrics cover invocation outcomes,
provider availability, transaction latency, abort classification, stale live
relationships, and rendering failures.

Applications install no global subscriber or metrics recorder on behalf of the
runtime. The session service owns runtime instrumentation initialization;
libraries only emit events and metrics.

## 15. Decisions and open questions

[ADR 0010](adrs/adr-0010-compile-application-resources.md) records the KDL,
Fluent and SVG application resource boundary.

| Decision                                   | Status                                                                 | Resolution path                                                                                                                               |
| ------------------------------------------ | ---------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Product scope                              | Decided: prove the hosted runtime before a full desktop                | [ADR 0001](adrs/adr-0001-adopt-a-runtime-first-product-scope.md).                                                                             |
| Runtime versus full-desktop boundary       | Decided: one runtime contract supports hosted and shell modes          | [ADR 0002](adrs/adr-0002-keep-the-hosted-runtime-independent-of-the-shell.md).                                                                |
| Object identity versus presentation        | Decided: identity is stable across presentations and applications      | [ADR 0014](adrs/adr-0014-separate-object-identity-from-presentation.md).                                                                      |
| Tool discovery versus capability grant     | Decided: discovery never grants authority                              | [ADR 0003](adrs/adr-0003-separate-discovery-authority-and-mutation.md).                                                                       |
| Initial document types                     | Decided: notes, dataframes, Mermaid diagrams, and bitmap images        | Enforce through roadmap scope.                                                                                                                |
| Developer authoring paths                  | Compact declarations and Rust                                          | [ADR 0004](adrs/adr-0004-require-interoperable-authoring-paths.md) and [ADR 0016](adrs/adr-0016-start-with-compact-currency-declarations.md). |
| Live relationship lifecycle                | Safety contract decided; transition details open                       | [ADR 0005](adrs/adr-0005-expose-live-relationship-state-explicitly.md); validate transitions against later slices.                            |
| Runtime wire protocol                      | Open                                                                   | Prototype in-process and local inter-process contracts without changing domain identifiers.                                                   |
| Storage engine and payload format          | Open                                                                   | Exercise migration, unknown-type preservation, and project export before selection.                                                           |
| GEM substrate boundary                     | Accepted: substrate contracts are production boundaries in hosted mode | [ADR 0007](adrs/adr-0007-make-the-gem-substrate-a-production-boundary.md).                                                                    |
| Rendering authority                        | Accepted: Enfilade resolves applicability but never owns rendering     | [ADR 0008](adrs/adr-0008-keep-enfilade-out-of-rendering-authority.md).                                                                        |
| Compositor and GPU renderer implementation | Deferred                                                               | Decide only when the hosted proving ground establishes product value.                                                                         |

*Table 3: Design decisions and resolution paths.*

## 16. References

[^1]: [Wayland architecture](https://wayland.freedesktop.org/architecture.html),
    accessed 9 July 2026.
[^2]: [XDG Desktop Portal
    documentation](https://flatpak.github.io/xdg-desktop-portal/docs/), accessed
    9 July 2026.
[^3]: [Building an Obsidian
    plugin](https://docs.obsidian.md/Plugins/Getting+started/Build+a+plugin),
    accessed 10 July 2026.
[^4]: [Étoilé LanguageKit](https://etoileos.com/etoile/features/languagekit/),
    accessed 10 July 2026.

### Vector workstation implementation for section 8.4

Burin owns one Krilla adapter shared by PDF, clipboard and print. Print accepts
only scenes resolved with a print intent so hidden printable layers and visible
non-printable layers cannot be confused. The ticket preserves physical page
coordinates. PDF coordinates are relative to the media origin. The adapter uses
the resolved accessibility tree for structure, logical text for marked spans
and shared shaped glyph positions for painting. Local coordinates and page
extents are limited to 14,400 points. The working comparison tolerance is 127
EMU (0.01 point). The testkit alone interprets output with Hayro. See the
measurements in the [Burin plan](execplans/1-0-4-burin-output-contract.md).

Lapidary propagates each ancestor's print exclusion to resolved items. PDF and
clipboard metadata identify visible, excluded commands by zero-based paint
ordinal in `screen-only-N` keywords. These are descriptive markers. Only the
print workstation guarantees exclusion. Its output is prepared with Krilla's
PDF/A-2b validation. No physical print job is submitted.

### Resource compiler implementation for section 8.2

Escutcheon owns resource identifiers, version checking and cross-references.
Only the compiler reads a resource source. A host supplies an in-memory bundle
or a directory capability. The application and the standalone checker use the
same schema and diagnostics. Clerestory owns placement and routing. See
[ADR 0010](adrs/adr-0010-compile-application-resources.md).

### Session boundary for applications

[ADR 0012](adrs/adr-0012-keep-window-policy-in-clerestory.md) separates
resource-driven window policy from host delivery. Applications bind declared
commands and provide scenes. Only Clerestory selects responders and restores
focus after a transient surface closes. The same state machine consumes
scripted and hosted events. The host receives scene geometry and accessibility
updates and retains ownership of native handles.

### Field editing and presentation

Clerestory owns provisional single-line input for the duration of a focus
visit. Application adapters own committed properties. Reuse the workspace
Unicode segmentation library for extended grapheme boundaries in the editor.
Cap both previews and committed text at 4096 UTF-8 bytes. Commit a candidate
only after the application's property setter accepts it. Discard provisional
text when a window loses focus, a host disables input or a different control
takes focus.

Use the same measured control tree to produce Lapidary furniture, hit targets
and accessibility nodes. The session positions content inside the canvas.
Exports consume the original content frame independently of the host.

### Publishing a hello-window export

Resolve the document carried by the presented frame with the same text service.
Generate every output before replacing a directory. Use a temporary directory
under the chosen parent and restrict publication to one validated child name. A
normal rename can only replace an empty directory. On Linux a forced
replacement uses an atomic exchange with the staged directory. The application
owns cleanup after publication. Failed staging leaves the original directory in
place. This is a visibility guarantee, without a power-loss durability promise.

### Raster font admission

Burin's text adapter owns the check that a retained face can be read by the
glyph engine. A layout implementation can return synthetic bytes. The Vello
adapter must admit each face once per frame before passing it to the glyph
library. A missing face reports the affected placement and prevents publication
of that frame. This check establishes readability of the selected face header.
It does not certify the contents of every font table.

### Workstation comparison for section 13.1

The
[generated pages](../crates/cabochon-substrate-testkit/tests/pdf/generated.rs)
exercise one authored scene through all eight outputs. Resolve again when
selecting paper visibility. Compare vector vertices and baseline origins within
0.01 point. Hayro reports image transforms in source pixel units. Rectangle
comparisons accept a cyclic change of starting corner while preserving winding.
Compare semantic geometry in exact EMU. Require matching screen and PNG alpha,
check marker interiors outside a one-pixel edge band at both raster scales, and
compare every pick with the scene hit test. Incremental publication must match
fresh pixels exactly. Written spans must equal the union of snapped damage
enlarged by one antialiasing pixel and intersected with the viewport.

### Local project revisions

The bounded local store in [ADR 0017](adrs/adr-0017-local-project-log.md)
replays committed transaction batches through Enfilade history. Providers
interpret their own payloads. A resolver follows semantic links independently
of object availability and presentation. The database is a private adapter
format. Project transfers use the versioned portable records.

### Runtime declarations and currency exercise

The runtime registry owns validated selector and provider identifiers so
declaration buffers can be released immediately. Linked inventory entries and
parsed declarations share one duplicate check. The runtime dispatches through
that same descriptor. Only trusted composition code installs a registry. A
declaration cannot issue grants.

The currency provider owns its compact declaration adapter, rational views,
payload codec and scene construction. A compact declaration supplies data for
fixed method roles. Direct Rust can construct the same definition. Both paths
share validation, the authority broker and the local store. Keep presentation
rates outside object identity. The caller chooses an authenticated principal
and consent policy. The provider constructs the target call, checks its
binding, and repeats authorization before publication.

### Currency exercise host

Use a separate local project for the exercise. Its initial source, document,
placement and base revision use the opaque identifiers from the currency
fixture. This keeps the two routes comparable across independent projects.
Subsequent revisions are fresh. Creating the source and inserting its
presentation are two user actions. Placement content stores the source, the
presentation key and head tracking. The enclosing envelope records the source
as a link. A document update validates the observed source head at publication.
A source edit leaves the document revision unchanged. The inspector derives
selector metadata from discovery and scope from current host policy. Keep
grants and editor state out of the serialized document.

### Knowledge project ownership

The workspace application owns a versioned catalogue and bounded notes.
Enfilade and the store remain the only identity and publication authorities. A
catalogue entry indexes a note identifier and its unique folder and title.
Folder names have no role in resolving links. Each note owns its location
history, ordered placements, text, outgoing links and undo history. Each
history cursor names an earlier revision of the same object. New edits record
the current head, while undo publishes the earlier content and its previous
cursor as a fresh revision.

The local session has exclusive access to one user-selected project. Editor
commands are the application boundary. Presentation code reads immutable
snapshots and cannot commit. The workspace may copy unknown envelopes only
through store import and export. An unavailable view cannot authorize an edit
or replace the underlying payload.

### Focused editor contracts

The workspace links typed provider adapters with `inventory`. Each adapter
validates a detached source and returns its canonical body, a full view and a
summary. A note resolves these views against the same snapshot as its own
revision. Only the focused command may publish source edits. Optimistic
revision checks apply before publication and undo follows a same-object
ancestor. Frame rows and columns are append-only so earlier cell addresses
remain stable. Paint retains straight alpha. The diagram adapter uses Logos and
Chumsky to locate errors in the supported flowchart subset. It retains the
complete draft even if projection fails.

### Workspace pages

The page adapter consumes a detached inspection result. It has no coordinator
handle. It lays out headings, text, tables, directed adjacency lists and
straight-alpha images in one Lapidary scene. Reject height overflow before
device output. Window edits publish through the same command processor as
direct edits. Reapply provider exclusions on every projection. Keep JSON
escaping in the single-line inspector independent of the stored source.

### Proving-ground decision

[ADR 0018](adrs/adr-0018-narrow-live-tools.md) limits live tools to an explicit
address-based formula exercise. The
[workflow comparison](knowledge-workflows.md) distinguishes observed continuity
from an outstanding human evaluation.
[ADR 0019](adrs/adr-0019-keep-formula-scope.md) retains the narrow scope after
testing the same tasks in a disposable Obsidian vault. Both environments
recovered the edited content. The ability to reuse numeric sources across a
move justifies the explicit tool.

### Live relationship observation

This refines
[ADR 0005](adrs/adr-0005-expose-live-relationship-state-explicitly.md) for
explicit refresh of a selected relationship. Reopen by identity. A move changes
the revision and preserves the address. A new process starts without grants.
Pending reads never survive restart. Use this priority order at each
observation.

| Condition                                                 | State      | Visible result                        |
| --------------------------------------------------------- | ---------- | ------------------------------------- |
| Any read lacks authority                                  | Denied     | None                                  |
| Authorized source unavailable or computation failed       | Broken     | Retain the previous success privately |
| A refresh is evaluating a pinned snapshot                 | Refreshing | Mark the operation in progress        |
| Current head differs from last successful source revision | Stale      | Mark the previous result as stale     |
| All prerequisites and source revisions match              | Current    | Last successful result                |

A new authorized refresh after recovery must read the sources again and
revalidate every grant and revision before the durable decision. Keep a prior
result on failure and never substitute zero. Stale and broken states require
explicit recovery. The model can display a cached result under authority. The
adapter may withhold a cache it cannot validate.

The [Stateright model](../crates/cabochon-workspace/tests/relationship.rs)
represents value and location independently. It invalidates pending work on a
move, edit, crash or revocation. A separate monitor tracks successful
decisions. The four source configurations, five cache configurations and five
reachable permission, availability and pending combinations give 100 states.
This is a finite safety check, with an explicit successful recovery sequence
from every state. It does not prove eventual service availability.

### Formula selectors and host boundaries

The workspace owns the mapping below. The tagged address persists both the
selector choice and its arguments. Neither a project nor a host supplies
executable provider code. Inventory links the declarations. The broker binds an
object to the provider found in the coordinator. The notes host accepts every
supported address, a focused host accepts its own and paint accepts none.
Discovery verifies the selected value is readable and emits only the applicable
method and tool name.

| Address   | Provider            | Selector      | Meaning                                     |
| --------- | ------------------- | ------------- | ------------------------------------------- |
| `entity`  | `cabochon.note`     | `entity.read` | One matching `name=integer` line            |
| `cell`    | `cabochon.frame`    | `cell.read`   | Zero-based `row` and `column` of an integer |
| `vertex`  | `cabochon.diagram`  | `vertex.read` | Numeric label of the node named by `name`   |
| `balance` | `cabochon.currency` | `amount.read` | Source amount in sterling hundredths        |

Logos and Chumsky parse the four arithmetic forms. A relationship stores one or
two selections in operand order, the expression, every observed revision and
the successful integer result. Repeated selections on one object share a
publication prerequisite. The broker issues a non-delegable read grant per
selection, expiring after 30 seconds on the monotonic clock. A separate
transaction authorizes `result.publish` on the output identity. The coordinator
validates the read set and checks grants after preparation. A revoked read
aborts the entire decision. Creating a relationship never updates an operand.

Each request owns a new session. A synchronous decision reports its refreshing
transition on completion. A status request recomputes from the authorized
project snapshot before presenting a current result. Verify a stale integer
against historical records under the same grants. Retain a stale currency
result privately because the existing balance selector only reads the current
revision. A failed observation does not overwrite the last successful
relationship. The trusted launcher mediates user approval. The local archive
and file owner remain inside this trust boundary.

The native formula panel reuses the same discovery and publication paths. The
panel previews the pinned selection and checks a fresh snapshot at insertion.
Its labels distinguish positional cells from named entities. A standalone panel
serves the selected object. Anchoring it inside a native editor and navigating
from source chips remain UI refinements. Only the page adapter constructs the
bundled text layout used by both native windows and exported pages. Panels own
edit buffers, never policy.
