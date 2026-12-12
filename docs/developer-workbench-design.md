# Live development workbench

Draft for application, accessibility and developer-tool implementers. Covers
[roadmap](roadmap.md) steps 7.1, 7.2 and 7.5. The
[Cabochon design](cabochon-design.md), accepted ADRs and
[currency contract](currency-contract-v1.md) govern existing behaviour. The
proposed [object protocol](object-protocol-design.md) defines invocation and
activation. The screens and commands below are proposals.

## 1. A converter built in the environment

A developer familiar with objects should be able to build a currency converter
from a blank project without Cargo, a terminal or an external editor. A Rust
developer should then be able to take over its implementation without
rebuilding the document. The first milestone only inspects an existing Rust
object. Each later milestone removes a manual step.

| Author action                                                   | Evidence visible in the workbench                                        |
| --------------------------------------------------------------- | ------------------------------------------------------------------------ |
| Create a project and choose the currency example                | The browser shows the source definition, example data and tests          |
| Define a GBP amount and its integer minor units                 | The editor explains the immutable base and validates the input           |
| Add sterling and euro presentations                             | GBP 12.50 and EUR 15.00 share one source at a fixed rate of six fifths   |
| Bind a field, a save command and two labels in a preview window | Keyboard and accessible actions invoke the same command                  |
| Insert the euro view into a note                                | The inspector shows separate placement and source identities             |
| Edit the conversion method and run examples                     | A wrong rate fails the fixture before activation                         |
| Activate a compatible implementation and edit the amount        | GBP 15.00 and EUR 18.00 appear in the existing window and note           |
| Switch to a prebuilt Rust implementation and reopen             | Identity, history, opaque fields and placement survive with fresh grants |

The compact example can declare the rate. Editing a method requires the
experimental executable binding in step 7.3. Use the fixed-rate example to
teach exact arithmetic. The workbench must explain an inexact result without
writing either amount. The example never needs a network connection.

## 2. One selection across tools

Use a hosted Clerestory application with Escutcheon resources. Keep workbench
policy outside the application substrate. The existing `cabochon-desk`
inspector and `cabochon-workspace` editor supply interaction examples. The
workbench is a separate client of the same runtime.

The selection contains a project, receiver, observed revision, binding
generation and optional presentation or source span. It carries no grants. A
navigation history stores the selection and return focus. Revalidate visibility
on every return. Moving a document preserves the receiver. A changed revision
offers refresh. A missing receiver offers recovery. Never retarget a command
based on a matching title.

| Surface       | Responsibility                                                              | Boundary                                                                     |
| ------------- | --------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| Browser       | Navigate visible documents, objects, providers, protocols, traits and tools | Page metadata and expand references on demand                                |
| Inspector     | Show identity, presentation, state and authority in that order              | Start read-only and label the difference between declared and granted access |
| Source editor | Show the selected method, callers, examples and diagnostics                 | Bind edits to an exact source version and retain unsaved buffers             |
| Workspace     | Evaluate a selected expression against a pinned receiver                    | Separate a private result from publication                                   |
| Designer      | Map a visible control to its resource and command                           | Recompile a candidate bundle independently                                   |
| Debugger      | Inspect an authorized paused invocation and its proposed effects            | Resume, abort or detach within the invocation budget                         |

Use the inspector conventions in chapters 18, 21, 24, 25 and 39 of the Cabochon
UI guidelines. Provide named commands for inspecting a selection, opening its
definition, evaluating, testing, previewing, applying and returning. Support
keyboard traversal, menu invocation and accessible actions. Announce status and
focus the first invalid field on failure. Keep errors available as text. Return
focus to the invoking control on dismissal or its nearest surviving parent.
Multiple selections expose only common operations and never imply a bulk write.

A visible method can lack source. In that case show its signature, origin and
permitted examples. Never manufacture a source location or invoke a getter
while drawing an inspector. Detect cycles by identifier and let a repeated
reference navigate back to the existing entry.

## 3. An executable workspace document

For this experiment, use an existing note as the workspace. Insert a cell as a
semantic embed owned by a development provider. A viewer without that provider
preserves the opaque embed and offers no execution action. This keeps the
experiment inside the note workflow and avoids introducing another
general-purpose document format.

Store ordered cells with stable cell identifiers, text, language and language
version, symbolic imports and explicit receiver references. An edit creates a
document revision. Keep running tasks, frames, closures, grants and transient
output in the session. Opening, scrolling, importing or rendering a document
never executes a cell. Reopen with output marked unevaluated. Inserting a
result into a document is a separate authorized operation with a choice of a
reference or an explicit copy.

Start with a selector form generated from a method descriptor. For example,
choose `amount.read` on the inspected amount and evaluate it with no arguments.
The result offers inspection of the currency and minor units. A later language
editor can express that same operation as a message send. Both use the same
invocation path.

1. Capture the selected text, source digest, cell, receiver, revision,
   generation and a fresh evaluation identifier. Resolve only declared imports.
   Request the minimum missing permissions at the point of use.
2. Run reads against the pinned snapshot. Preview edits against a private
   copy with an explicit set of inputs. Forbid irreversible effects in
   previews, including portal requests and writes to other applications.
   Methods that cannot separate effects cannot preview.
3. Display the candidate change, affected visible presentations and required
   write scopes. Mark it provisional. Discard it on cancellation, edits to the
   input, revocation or selection change. Reject out-of-order replies.
4. On Apply, obtain fresh authority and begin a new transaction. Revalidate
   all input heads and the binding generation. Recompute from the captured
   inputs. A changed proposal requires a new preview and confirmation. After
   commit, show the receipt and invalidate dependent views.

A cell has at most one active evaluation. Cancel its predecessor on rerun and
discard any subsequent reply from it. Limit retained output per cell and across
the session. Truncate only diagnostic display with an explicit marker. Reject
oversized semantic results. A denied read clears prior output, accessible
descriptions and inspector caches derived from it.

## 4. Source, resources and live edits

Preserve a mapping from a command identifier to its resource declaration,
localized label, selector binding, method source and examples. The mapping
belongs to the application adapter. [Escutcheon](escutcheon-v1.md) describes
controls and commands without knowledge of object storage or script syntax.

Selecting a field in the designer reveals the associated declaration. Changing
a label recompiles only the candidate resource bundle. A duplicate shortcut,
missing translation or unknown command reports a location and keeps the last
valid window interactive. Preserve the focused control by stable identifier
when installing a valid preview. A resource-only edit cannot replace executable
behaviour.

Save source as a draft before activation. Compile and run examples in a
disposable project. Display a diff of changed selectors, required access and
affected bindings. Installation follows
[the activation sequence](object-protocol-design.md#4-replace-behaviour-safely).
A failed installation preserves the draft and old behaviour. Source editing
undo affects the draft. Document undo creates another object revision. Rollback
activates a prior compatible implementation. Label these three commands
separately.

## 5. Debug a transaction

Begin with a read-only timeline for one explicitly selected invocation. Show
the receiver, selector, authorized scopes, read revisions, prepared changes,
pending invalidations and final decision. Report a denied call without argument
values. Keep this local inspection data separate from operational tracing. Do
not persist frames or grant material.

For interpreted code, map a breakpoint to a method digest and byte span. Pause
only at an engine safe point outside locks. Step, resume and abort apply to
that invocation. A watch uses the read-only preview path. Native methods
without source maps expose entry and return events only. An unmapped or
replaced breakpoint becomes visibly unbound.

A pause consumes the original deadline. Expiry or withdrawal closes the
inspection view, discards tentative effects and rejects resume. Detaching
aborts an undecided write. If the coordinator has already decided, show the
recorded outcome. No debugger action rewinds an external effect.

## 6. Acceptance and limits

Run the converter journey on a private hosted display through both physical
keyboard input and the accessibility tree. Verify identity and revisions from a
separate reopened client. A screenshot alone cannot detect a copied amount.
Capture stable diagnostic and accessibility snapshots alongside semantic
assertions for changed and unchanged objects.

Cover pairs of binding, locale, editor surface, input path and grant state.
Exercise the full combinations of paused write, grant loss and restart, and of
edited cell, replaced binding and late completion. Assert that stale results
never appear in either the window or accessible text.

For the developer comparison, observe the first useful presentation, recovery
from an incorrect rate and transition to Rust. Record attempted steps,
unassisted completions, errors and requests for help with consent. Exclude
source text and values. Keep scripted conformance distinct from participant
evidence. If the first usable result requires Rust knowledge, revise the entry
path before expanding the language surface.
