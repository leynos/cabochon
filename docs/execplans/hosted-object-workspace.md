# Deliver the hosted object workspace through roadmap phases 1–4

Status: IN PROGRESS

## Purpose / big picture

Open one document, insert an editable currency object, then work across notes,
tables and diagrams without losing identity. A formula must report loss of
access without revealing a value. The first independent demonstration is a
resource-driven hello window with no object provider installed.

## Constraints

Follow the four approved step 1.0 plans in the order in
[the contents](../contents.md). Keep their proof obligations, fixture contracts
and acceptance commands. Use a prerequisite-first GitHub stack for the
requested unattended delivery. Base each dependent change on the validated
predecessor and preserve its separate review boundary. Leave host packaging and
a compositor to phases 5 and 6.

## Tolerances (exception triggers)

Stop promotion of a layer on a failed gate, a lossy import, an unauthorized
read or an unresolved proof. Keep experimental work isolated if user evidence
does not support widening scope. Never infer human preference from test runs.

## Risks

Stale providers can publish over a later revision. Recheck the complete read
set before publishing. Geometry adapters can drift, so compare actual output
with an independent scene oracle. Exercise recovery after each durable write.

## Progress

- [x] (2026-12-12) Exercise the resource-defined sample in a private
  Weston session. Compare scripted menu, keyboard and composition events with
  headless delivery in three locales.

- [x] Inspect baseline, approved plans, interface guidelines and references.
- [x] Record
      [the identity decision](../adrs/adr-0014-separate-object-identity-from-presentation.md)
  for roadmap 1.1.1.
- [x] Establish physical units, affine bounds and retained scene validation
  in the [Lapidary plan](1-0-3-lapidary-scene-contract.md).
- [x] Render a serialized bilingual scene on all eight workstations and
  exercise the export example. Validate the print file with Krilla and read the
  result independently with Hayro.
- [x] Complete step 1.0 and establish the remaining workspace boundaries.
- [x] Validate 1.2.1 selector discovery and invocation authority with linked
  declarations, monotonic expiry, delegation and pre-dispatch checks.
- [x] Validate 1.2.2 with Stateright. All 256 states satisfy the publication
  invariant. Both negative controls expose mixed generations. Check each phase
  separately because an arbitrary journal mismatch can also show complete loss
  or an aborted early write.
- [x] Exercise 1.2.3 through the broker and an in-memory journal. Inject
  faults into the reference adapter and check the first failed observation.
- [x] Define 1.3.1 in the [shared contract](../currency-contract-v1.md).
  Check identities, selector declarations, decisions and both conversions.
- [x] Run 1.3.2 through Rust, compact and Objective Rust-shaped
  definitions. The cross-binding scenario retains the original document
  placement and shows the new euro amount.
- [x] Run the Rhai trait comparison and record the 1.3.4 selection in
  [ADR 0016](../adrs/adr-0016-start-with-compact-currency-declarations.md).
  Script mutations establish that dispatch actually used both methods.
- [x] Exercise real provider recovery through the persistent adapter.
- [x] Reopen currency embeds through both authoring routes.
- [x] Exercise knowledge workflows and record the evaluation decision.
- [x] Validate formula discovery, refresh and recovery, then audit the stack.

## Surprises & discoveries

The root still ships a greeting. The four approved plans reserve ADR numbers
0009–0013. The current development profile already uses LLVM.

## Decision log

- 2026-12-12. Retain the root executable during substrate work. Use the
  ExecPlans and GitHub Stacks skills for delivery. Firecrawl returned a preview
  article for the SwiftUI link, so do not infer authoring performance from it.

- 2026-12-12. Start the independent 1.1.3 history boundary after the 1.1.1
  and 1.1.2 decisions. Continue substrate work in the approved dependency
  order. Exercise creation, conflicts, stale undo, tombstones and mixed batches
  through `cargo test -p cabochon-enfilade` and the workspace gates. Preserve
  provider bytes exactly and reject a conflicting last change without
  publishing an earlier one.

- 2026-12-12. Establish runtime discovery and authority separately from
  history publication. Check generated combinations of subject, target,
  selector, access mode, expiry and delegation. Exercise absent, unknown,
  inactive and active transactions at the callback boundary. Use a manual
  monotonic clock, a linked registration and a captured decision sink in
  `cargo test -p cabochon-runtime`.

- 2026-12-12. For 1.2.2, model one coordinator, one transaction, two
  providers and two independent object heads. Each object has old and new
  generations. A durable prepare survives provider loss. One atomic durable
  decision selects both prepared versions. Materialization is independent per
  provider. Explore all reachable states with Stateright, including repeated
  crashes, restart, invalidated read sets and cleanup. Check both head values
  against the decision independently. Require witnesses for commit, abort,
  recovery and interrupted materialization. Deliberately publish one prepare
  early and drop a durable prepare on crash in separate negative models. Both
  must yield counterexamples. Run
  `cargo test -p cabochon-runtime --test recovery` and all workspace gates. The
  model cannot establish filesystem durability or progress without eventual
  availability.

- 2026-12-12. For 1.2.3, exercise one disposable object through an external
  test adapter. Compare independently supplied discovery and query results,
  published revisions and opaque extension bytes. Denied writes must never
  reach a provider. Preparing a change leaves the old view visible. Restart
  twice before and after a decision, then submit a stale edit. Run
  `cargo test -p cabochon-runtime --test provider` with faulty adapters for
  each observation, then all workspace gates. Keep the adapter independent of
  runtime types and use the public broker and history in the reference test.
  This test addresses one participant. The state model covers atomicity between
  participants.

- 2026-12-12. For 1.3.1–1.3.4, use one versioned JSON example of a
  sterling amount, a rational euro conversion and a live placement. Check the
  fixture independently with `cargo test -p cabochon-provider-testkit`.
  Exercise direct Rust and declarations over one public broker in the authoring
  spike. Compare a trait-based dynamic implementation against that same fixture
  and cross-read edited values. Run each candidate on invalid input. Count
  authored constructs, steps to first output and required host facilities. Keep
  empirical developer preference an open question. Run the workspace gates for
  each layer before recording a selection in an ADR.

## Outcomes & retrospective

The baseline passed 284 tests and one doctest at `466efbd`. The draft stack now
covers the hosted substrate, currency, linked notes, three focused editors and
an explicitly authorized formula. A disposable Obsidian vault now provides a
desktop comparator. Human preference remains unmeasured. Verus checked 28
obligations and Kani passed six harnesses for the selected Lapidary kernels.

## Context and orientation

Start at [the roadmap](../roadmap.md), [design](../cabochon-design.md) sections
3–15, [terms](../terms-of-reference.md) sections 5–7 and ADRs 0001 through
0008. Read chapters 7, 8, 18, 21, 26–32 and 36 under
`../../cabochon-ui-guidelines/book`. Install the pinned development tools via
`make install-build-tools` on Linux. Use the Rust Router skill for Rust work.

## Conformance basis

Roadmap checkboxes define release evidence. ADRs 0002, 0007 and 0008 separate
host, graphics and semantic concerns. ADRs 0003–0005 govern invocation,
interoperability and recoverable states. The reference application must
exercise command, keyboard and accessible paths against the same resources.

## Verification plan

### Abstract model

Model committed content as a finite map from opaque identities to revisions,
links and payloads. A transaction holds a private candidate map. A commit
publishes the entire candidate or retains the previous map. A live edge stores
a last authorized observation separately from its visible state.

### Invariants and lemmas

A successful invocation lies inside the grant at the injected instant.
Discovery cannot change grants. Crash recovery selects a complete map. A denied
observation cannot reveal a cached result. Derive proof obligations from
production transitions and compare them with independent map traces.

### Axioms (trusted, not verified here)

The platform supplies durable atomic replacement where the storage adapter
requires it. Verify adapter behaviour separately. No proof admissions.

### Methods per obligation

Use rstest and rstest-bdd at public boundaries, proptest for graph round trips
and grants, and focused insta snapshots with semantic assertions. Use Kani for
bounded interleavings and Verus for arithmetic invariants via pinned
rust-prover-tools. Add Stateright if independent actors enter the design.

### Formal verification decision

Keep numerical and publication proofs separate from observable application
tests. A proof about a kernel cannot establish a working editor.

### Suggested BDD features

Insert, switch presentation, restart and reopen. Remove a provider, undo a move
and recover. Revoke a formula read during refresh and inspect the view.

## Plan of work

### EP-M1 Build the substrate and provider boundary

Execute the indexed plans for 1.0.3, 1.0.4, 1.0.2 and 1.0.1. Ratify identity,
then implement 1.1–1.2 in independent runtime and provider-test crates. For 1.3
run one neutral fixture through Rust, selector declarations, an Objective Rust
variant and a dynamic trait prototype. Record concepts, steps, diagnostic
quality and escape paths in the selection ADR.

### EP-M2 Reopen the currency document

Implement 2.1–2.2 with opaque payload retention, two presentations, resource
commands and an inspector. Compare both authoring routes in hosted and direct
modes. Reject revision conflicts without changing committed bytes.

### EP-M3 Evaluate knowledge work

Implement 3.1–3.3 with note links, transactional embed undo and focused
dataframe, Mermaid and paint editors. Compare the same research note,
calculation, diagram correction and image annotation in Obsidian. Count
completions, switches, stale views and provider failures without content.
Record the observed scope decision in an ADR before promoting live tools.

### EP-M4 Exercise live tools

For 4.1–4.2 explore refresh, move, denial, crash and restart. Parse formulae
with Logos and Chumsky. Drive selection across all four scalar sources,
including incompatible controls. Exercise denial, crash and restart triples.

## Milestones and plateaus

Land each independently reviewable contract below its consumers. Preserve the
working hello window, currency exercise, knowledge workflow and formula
exercise as successive regression fixtures.

## Concrete steps

From the root run `make fmt`, `make markdownlint`, `make nixie`,
`make spelling`, then sequentially `make check-fmt`, `make lint` and
`make test` for every layer. Run `make kani` and `make verus` for each
proof-bearing layer after installing with `make install-kani` and
`make install-verus`.

## Validation and acceptance

Apply the above commands at each milestone. Require matching geometry on all
eight targets in M1, original identities after reopen in M2, retained editable
content through failures in M3 and no unauthorized value in M4. Inspect each PR
base and head with `gh stack view --json` and `gh pr view`.

## Idempotence and recovery

Use fresh fixture directories for every run. Preserve failing traces and replay
the smallest counterexample before rerunning the full gate. Resume at the first
unverified layer after checking Git ancestry.

## Artefacts and notes

Keep logs in `/var/tmp`. Record proof bounds, actual commands, decisions and
unresolved evidence in the relevant layer before marking roadmap tasks done.

## Interfaces and dependencies

Keep Lapidary independent of Enfilade. Register linked providers via inventory,
inject time via monotony and expose typed identity wrappers. Reuse applicable
bounding and diagnostic crates from
[Netsuke issue 1205](https://github.com/leynos/netsuke/issues/1205).

## Revision note

2026-12-12. Created the cross-phase plan to coordinate existing substrate plans
with the dependent provider and application work.

2026-12-12. Recorded the durable identity decision independently of the
remaining graphics work. The persistence and undo examples now supply
acceptance cases for M2 and M3.

## EP-M2a Preserve provider data through project moves

Use the existing history transition for each imported or prepared batch. Keep
all committed JSON records, including fields the reader does not know. Link
targets are semantic identities. Missing external targets remain links. Retain
opaque bytes separately from revision metadata. Compare object and revision
identity, links and exact payload bytes after generated round trips. Reject a
stale parent, changed provider, reused token, malformed record, size overrun or
missing blob before exposing a new snapshot.

Use a single redb database opened through a directory capability. Stage one
validated batch in private durable storage. Serialize writers, repeat expected
read and grant checks at publication, and publish a single decision with the
new project snapshot. Discard undecided work on restart. Keep the last snapshot
visible to readers until commit. A retry by transaction identifier must
distinguish a lost reply from a new request. Probe process termination both
before and after publication and verify that two related heads are always old
together or new together. Exclude grants from project exports.

Run `cargo test -p cabochon-store`, the desktop and workspace gates above,
`make audit` and the recovery model. Treat any split observation, missing
extension or unbounded allocation from a declared length as a failed gate.
Storage engine guarantees remain premises. The existing finite model checks
visibility and recovery order, while the process tests exercise the adapter.

- [x] Generated cyclic graphs of unknown objects retain their reachable
  identities, links, payloads and extensions through repeated imports.
- [x] Abrupt process exits before and after the decision recover two related
  revisions together. Denied or divergent transfers preserve the prior log. A
  full abort table rejects preparation before the store becomes uncertain. The
  process checks cover interruption on local storage. Media faults and power
  loss remain outside the test model.

## EP-M2b Bind and render a currency provider

For roadmap 2.1.2 use the compact grammar and direct bindings from
[ADR 0016](../adrs/adr-0016-start-with-compact-currency-declarations.md).
Promote the prototype's grammar for compact declarations only. Accept an owned
declaration from a file as well as linked Rust metadata. Drop the source before
discovery to rule out accidental static-only registration. Declare access and
kinds from method roles. Reject duplicate names, ambiguous presentations,
excessive source length and invalid rates before binding. Keep the selector
fingerprint independent of presentation rates.

Validate both routes against the same external currency fixture, including
read-only writes, missing grants, conflicts, expiry at publication, durable
restart and extension preservation. Reuse the history, capability and
publication contracts. A grant must match the actual target, provider, selector
and active transaction at dispatch and at the final decision. Use checked wider
multiplication for exact rational conversions. Reject fractional minor units
and overflow. Derive scene and accessible text from the same projection. Render
all eight workstation outputs in integration tests. Run the workspace gates,
`cargo test -p cabochon-currency` and `make test-hosted`. Preserve the common
document placement for 2.1.3.

- [x] Both bindings can create an object, reject unauthorized calls, reopen
  one another's edits and retain the fixture extension. The presentation
  scenario checks all eight outputs. An expiry between preparation and
  publication preserves the old head.
- [x] Isolate the trace consumer in its own integration executable. Shared
  call-site interest during concurrent plain Cargo tests could otherwise hide
  dispatch events from a thread-local subscriber.

## EP-M2c Reopen an inspectable placement

For 2.1.3 and 2.2 build a small project application in `crates/cabochon-desk`.
Open an existing directory using the coordinator. Scope the currency exercise
to its own project with the identity keys from the version one fixture. Give
subsequent revisions fresh keys. Creation of the amount and insertion in the
document are separate commands. Failure of insertion leaves an editable source.
Preserve source and placement through reopen and change only the document on
presentation selection.

Compile menu actions, buttons, inspector fields, status strings and shortcuts
with Escutcheon. Present a composed Lapidary document in Clerestory. Reuse the
direct commands for desktop replay and inspect the public shell outcomes.
Compare all eight device representations, including the print job, with the
source placement. Exercise direct Rust and compact source, detach and reopen,
denial, malformed provider values and stale edits. Compare heads and export
bytes before and after each refusal. Run the workspace gates and
`make test-hosted` on the new executable, including restart across modes.

The direct process and private Weston exercises passed. Both bindings reopened
the same project across processes. The malformed source and placement cases
compared the full archive after refusal. The hosted test isolates the
application diagnostic from session bus startup messages. Manual evaluation on
a personal desktop remains separate.

## EP-M3a Keep note links stable

Implement roadmap 3.1 in the workspace application. A fixed catalogue object
indexes notes by opaque identity. Folders come from a validated relative path.
Reject duplicate locations. The catalogue and note become visible in one
coordinator batch. References, including cyclic links, use identity. Object
edits retain links in the store envelope. Use a bounded typed JSON command on
standard input so separate editor processes can share a project.

Represent each placement by a unique key, source, intent, width and optional
pinned revision. Read from a single snapshot. Distinguish an unknown provider
from a disabled provider, absent object, malformed body and stale pin. Retain
the placement on every failure. Keep an undo cursor in the note pointing to the
previous revision. Publish a fresh copy on undo using the old cursor. Reject
missing or cross-object cursors. Check optimistic heads before writes.

Run the common gates above plus focused process tests with temporary projects.
Compare tree and links across moves, restart and archive import. Check undo
after text, insertion, removal, reorder and presentation changes. Compare
opaque content before and after each operation. Add the focused editors and
device presentations in EP-M3b before evaluating continuity.

The focused process tests preserved both directions of a cycle through move and
import. Five undos restored each prior placement sequence. Tests also imported
forged note bodies and foreign history cursors. The note owns its location
history and publishes directory updates atomically with its own edits so undo
cannot revert unrelated catalogue changes.

## EP-M3b Open focused editors

For 3.2, add inventory-discovered providers to the workspace. A focused editor
receives a source identity and expected revision. It owns typed changes and
records an undo cursor. An embedded view invokes the same projection after
restart. Bound rows, columns, text, flowchart grammar and raster dimensions
before generating a scene. Keep invalid diagram source and a line and column
diagnostic in the focused editor. Use a small documented Mermaid flowchart
subset with a Nixie-validated reference.

Render a selected note as a physical page with a heading, body, live placements
and labelled failures. Open the same page and focused editors in Clerestory,
using resource-defined commands. Exercise independent processes for host and
focused editor. Compare pins, identities, undo, recovery and export after
disabling components. Check the common gates, hosted suite and focused process
tests before promoting the layer.

The focused process matrix passed with three independently registered adapters,
two live placements per source, summary and unavailable views, provider
disablement, restart and undo. The Mermaid fixture supplies the reference
syntax for Nixie. Desktop presentation remains the next layer.

The page matrix exercised private Weston for note saves and focused edits,
native keyboard activation in Xvfb, and independent direct reopens. A multiline
diagram exposed a single-line input limitation. Escaping only the inspector
draft preserved both literal backslashes and newlines. Full-page output
presents diagram edges as labelled adjacency lists. Manual desktop and
individual assessment remain separate.

## EP-M3c Measure the proving ground

For 3.3 run four workflows on a disposable project. Move a linked note, revise
a typed amount, repair a diagram and annotate a pixel. Count a task only after
the independent reader observes its expected value. Include a disabled
provider, a stale pin and a recovery read. Count application switches from
consecutive operations. Use a local metrics recorder with a fixed allowlist.
Return counts only. Check that private text, paths, names and identifiers do
not appear in the report.

Compare with the documented Obsidian routes for internal links, Bases, Mermaid
and embedded image files. Separate documentation evidence from observed use.
Limit any positive decision to demonstrated continuity and record the human
evaluation gap. Run focused process tests, the common gates and the evaluation
on the fixture before recording the outcome.

The automated run matched all four endpoints with eight context changes. A
pinned view remained stale during the injected failure sequence. Two provider
failures and one refusal were observable. The restored pixel and placement
identities matched. No established Obsidian vault or participant observation
was available. ADR 0018 narrows the engineering scope. Human comparative
evidence remains open.

## EP-M4a Validate explicit relationship outcomes

Apply ADR 0005 to the narrowed exercise in ADR 0018. Explore the transition
relation for one persisted result and one address with two possible values and
locations. The source is a stable identity. Runtime restart drops volatile work
and authority. Every observation checks current policy first. A refresh can
publish only a value read under authority from the expected revision. Failure
retains the previous success privately. Invalidate pending reads when the
source moves or changes. Exclude scheduling fairness and persistence faults
already covered by EP-M2a.

Use Stateright breadth-first search to exhaustion. Check that current agrees
with the source, denial hides the cache, refresh failure preserves the previous
success, and recovery can reach current again. Inject omission of the authority
check and loss of retained data to demonstrate sensitivity. Run the focused
model test and the full gates before accepting the model.

## EP-M4b Apply formulae at the selection

Use typed selectors for note fields, frame cells, labelled flowchart nodes and
currency balances. A tool query accepts a selection in a specific host.
Unsupported objects never offer a formula. Resolve addresses through a scoped
broker grant for each source. Persist expression, addresses, revisions and
successful result in one relationship object. Use a checked integer grammar and
reject mixed units. Keep authority outside the project. Include every source
revision in the commit read set and validate grants again at the decision.
Repeat across independent processes, source moves, provider outages and
withheld or revoked grants. Inspect every response for leakage. Run the common
gates including the model after integration.

EP-M4a checked 100 states with
`cargo test -p cabochon-workspace --test relationship`. Three faulty policies
lost the cache, invented a value or exposed denied data. The checker found a
counterexample for each. EP-M4b must repeat the cases against the actual
coordinator and broker.

## EP-M4b Evidence and limits

The selection matrix exercised four providers, the notes host and focused
hosts. Separate processes reopened authorized, denied and unavailable
relationships. A note move left its diagram sum stale at 10. Refresh after a
further edit produced 20. Late withdrawal and replay with an old revision
preserved the previous archive. The native keyboard exercise changed a
multiplier and committed 48. Forged current and historical caches failed
validation. The Stateright crash event and injected outage cover provider loss.
Process supervision belongs to the later desktop work.

Use `make test-hosted`, the common gates, `make verus` and `make kani` for the
combined tree. Audit each draft's base, head and checks against the local stack
before handoff. Keep the stack unmerged. The initial ADR 0018 left the desktop
comparison in 3.3.3 open until the follow-up below. Phase 4 exercises only the
narrower engineering decision. The formal results apply to the selected kernels
and bounded models. They do not establish whole-application refinement.

## EP-M3d Revisit the scope decision with a desktop comparator

Use a clean Linux Obsidian installation on a private display, a fresh vault and
the standard workflows in the
[comparison protocol](../knowledge-workflows.md#desktop-comparison). Exercise
the four tasks through native input and inspect files and rendered results
independently. Keep imported personal content, plugins, application binaries
and screen captures outside the repository. Repeat
`cargo test -p cabochon-workspace --test notes evaluation::workflows` and
`cargo test -p cabochon-workspace --test notes formula::across_documents`.
Require the same logical outcomes and record distinct failures and recovery
paths. Run the common gates on the resulting record.

The first rehearsal used a valid diagram and a cost of 4. A keyboard rename
attempt edited the body. Restore the body and use the inline title. Repeat on a
clean vault with an invalid diagram and a cost of 5. The second run completed
the four representative tasks. A missing image was still visible after removal
and reported missing on reopen. The restored image updated in place. The
two-source Cabochon workflow preserved the output identity while updating its
value. [ADR 0019](../adrs/adr-0019-keep-formula-scope.md) records this direct
individual benefit and the limits of the evidence. This follow-up evaluates the
narrow experiment authorized by ADR 0018 without changing the earlier decision
or requiring a participant study.
