# Architectural decision record (ADR) 0014: Separate object identity from presentation

## Status

Accepted on 2026-12-12. An object retains one opaque identity across revisions,
applications, projects and presentations. Explicit duplication and derivation
allocate fresh identities.

## Date

2026-12-12.

## Context and problem statement

A research note can show one currency amount twice, as a compact value and as
an editable table. A third application can change the amount while the note is
closed. Reopening must resolve both placements to the same source, preserve
each view choice and detect edits based on an obsolete source revision. A
missing table provider must leave the reference repairable.

## Decision drivers

- Preserve links through moves, renames, application switches and migrations.
- Prevent stale writes and accidental authority transfer.
- Distinguish a changed amount from a changed placement.
- Make copying and restoring a graph deterministic in the presence of cycles.

## Decision statement

For durable semantic objects shared across applications, use a globally unique,
opaque `ObjectId` allocated at creation and never reassigned. Pair it with an
opaque `Revision` when committing edits and store presentation instances in the
containing document. This keeps source history independent of display, export
and placement choices. The runtime owns identity allocation and collision
checks. Providers own payload interpretation.

## Options considered

- Paths and application-local row numbers lose meaning on move or reindex.
- Content hashes alone conflate independent equal amounts and change after
  every edit.
- A durable identifier plus revision and placement records preserves both
  sharing and independent presentation history. It requires explicit conflict
  and graph-copy policies.

## Decision outcome

### Lifetime and history

Saving, moving, renaming, reopening, provider replacement and changing a view
retain the identifier. Deleting the final placement does not delete the source.
Explicit deletion retires the identifier and leaves a tombstone so retained
links resolve to a missing source. Restoration of that same object can revive
its identity. A different object cannot claim it.

A successful content change publishes a fresh revision with its predecessor.
The runtime compares tokens for equality and consults recorded ancestry for
ordering. Clients cannot increment tokens or infer order from their spelling.
An edit supplies the expected revision. A mismatch reports conflict before
publication. Abort and cancellation leave committed history intact. Undo
commits the previous content under a fresh revision on the same identity, so a
draft based on the original token stays stale.

### Presentation and placement

A reusable presentation definition has its own stable identifier. A document
stores a separate instance identifier for each placement, the source
identifier, the chosen definition, layout and any revision binding. Live
bindings resolve through authorized reads. Pinned bindings name an exact
revision. A resolved scene node identifies drawing or interaction geometry
only. Neither a node nor an instance identifier authorizes a source read.

Changing one placement commits a document revision without changing the source,
the definition or other placements. Editing a shared definition needs its own
authority and revision check. Zoom and focus are local view state. When a
provider or definition is unavailable, preserve the instance and show a
labelled placeholder. Never replace its stored choice with a fallback.

### Duplicate, derive and export

A duplicate copies the owned closure by default. Duplicate with contents also
copies explicitly included referenced objects. Compute the closure and allocate
one fresh identifier per member before copying payloads. Rewrite every edge
whose target is in that map, preserving cycles and sharing. Retain external
targets and allocate fresh placement identifiers in copied documents. If an
opaque payload needs rewriting and the provider cannot do so safely, fail the
copy before publishing any member.

A derivation starts independent history and records a typed relationship to the
source and originating revision. Any live updates use
[ADR 0005](adr-0005-expose-live-relationship-state-explicitly.md). Neither
operation copies grants.

A presentation export leaves source identity and history untouched. A portable
bundle preserves identities, revisions, unknown fields and the declared data
closure. Exclude grants and host secrets. Import missing identities only after
checking for collisions and tombstones. Reuse an identical revision with
identical content. Reject different content under the same token. Import a
known descendant through a checked commit. Older, divergent or unverifiable
history requires explicit restore or conflict resolution. A restore creates a
new revision. An explicit duplicate records the old-to-new mapping.

## Supporting evidence

[Technical design sections 7 and 15](../cabochon-design.md#7-domain-model)
require presentation-independent identity.
[ADR 0003](adr-0003-separate-discovery-authority-and-mutation.md) governs
authorization and transactional publication.
[ADR 0008](adr-0008-keep-enfilade-out-of-rendering-authority.md) separates the
semantic graph from rendering.

For a document with two references to one independently owned amount, a default
duplicate retains both targets. Including the amount in the copy creates one
new amount shared by both new placements. Exporting either view creates no
semantic object. These cases distinguish all three operations.

## Consequences

Storage must retain ancestry, tombstones and placement records. Import and
duplication require atomic graph updates. A provider contract must expose links
that need remapping. The storage engine, identifier encoding and wire protocol
remain open. [Roadmap tasks 2.1 and 3.1](../roadmap.md) must exercise the
persistence and undo rules through public operations.
