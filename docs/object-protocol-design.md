# Reflective object protocol and live replacement

Draft for runtime, storage and binding implementers. Scope covers steps 7.1 and
7.4 of the [roadmap](roadmap.md). The [Cabochon design](cabochon-design.md) and
accepted ADRs take precedence over
[proposed ADR 0020](adrs/adr-0020-bind-behaviour-through-object-protocols.md).
The requirements below describe proposed behaviour.

## 1. Inspect an unfamiliar object

A developer selecting an amount in a document should be able to discover its
operations, try a change and replace the implementation without recreating the
amount. The document must keep its reference even when the implementation
disappears.

Today the [registry](../crates/cabochon-runtime/src/registry.rs) records a
provider, selector, access mode and input and result kinds.
[`Broker::dispatch`](../crates/cabochon-runtime/src/lib.rs) checks a call
before entering a caller-supplied closure. An inspector cannot infer a callable
implementation from that metadata. Extend the trusted host to pair each
validated descriptor with its adapter. Keep grants and the transaction
coordinator outside language engines.

A protocol is a named, versioned set of selector contracts. A binding maps a
provider and protocol version to one checked implementation in a project. A
generation identifies one activation of that binding. Multiple objects can
share it. Replacing a binding affects every receiver using it. The approval
view must identify that scope. A trial on one receiver uses a private preview.

## 2. Values, references and descriptions

| Concept          | Contents                                                                               | Lifetime and ownership                                         |
| ---------------- | -------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| Object reference | Project scope and semantic object identifier                                           | The project resolves it to a revision under policy             |
| Snapshot         | Object reference and immutable revision                                                | A pinned read cannot silently follow a changed head            |
| Protocol         | Stable name, version and ordered method descriptors                                    | The host validates the provider's declared implementation      |
| Method           | Selector, argument and result types, access and declared failures                      | Optional documentation and source locations may be unavailable |
| Activation       | Provider, protocol version, source and artefact digests, generation and payload schema | The coordinator records a durable active choice                |
| Execution handle | Session-local reference to a closure, task or activation frame                         | Owned by the engine and invalid after cancellation or restart  |
| Grant            | Subject, binding, receiver, selector, scope and expiry                                 | Broker-owned, revocable and excluded from persistent values    |

Object equality compares the same semantic identity within the resolved
project. Revision equality also requires matching revisions. Import resolves
project scope anew and preserves the stored identifiers. Rebinding changes
neither equality test. A copied identifier conveys no authority.

Start with unit, Boolean, signed 64-bit integer, validated UTF-8 text,
currency, object reference and bounded lists, records and tagged variants. Use
a named record for multiple arguments. Reject duplicate fields, missing
required fields, unknown tags, invalid references, overflow and implicit unit
changes. Declare optional fields with defaults. Distinguish absence from unit
and an explicit error. Reject cycles in value trees. Represent graph cycles by
references. The provider retains unrecognized stored fields when writing a
known payload.

Validate depth, element count and encoded bytes before allocating nested
values. Start the experiment with 16 levels, 4096 elements and one mebibyte per
message, including the envelope. Apply the smallest applicable host, selector
and session limit. Reject an oversized request before provider entry and an
oversized result before exposure or commit. Large documents stay behind
explicit selectors.

A closure captures execution values with lexical scope. It cannot capture a
transferable grant. Saving an object requires a provider-defined, versioned
payload and an explicit create transaction. Saving a closure, foreign pointer,
paused frame or live task fails at the offending field. Stored method source
remains inert until a separate activation decision.

## 3. Discovery and dispatch

Expose the following operations through a trusted host adapter. These names
describe responsibilities and do not reserve a wire format.

1. **Describe** an already visible receiver. Return the permitted metadata
   in selector order, including protocol version and generation. Loading this
   view cannot run a getter, compile source or enumerate hidden objects.
   Reading documentation, relationships, history or source needs its own
   applicable permission.
2. **Resolve** the chosen selector against that generation. Check arity,
   type and size. Reject ambiguity, a changed generation or incompatible
   protocol before any fallback. A missing method never dispatches by name to
   another provider.
3. **Invoke** with a host-authenticated subject, scoped grant and deadline.
   The broker checks the selected binding and calls only its registered
   adapter. A write also requires an active transaction and expected head. Each
   nested send re-enters the broker and shares the remaining budget. Pass only
   explicitly delegated, narrower authority to a callee.
4. **Observe** a read after validating the result and rechecking authority
   and generation, including after suspension. Discard late completions.
   Preserve the failure classes for denial, unavailable method, invalid value,
   conflict, timeout, cancellation and provider failure. Return bounded
   diagnostics without private operands.
5. **Prepare** a mutation as a candidate payload plus its read set. Only
   the coordinator may publish. Validate the complete read set, target head,
   generation and grants together at the decision boundary. Return a receipt
   for the committed revision or a typed refusal.

An asynchronous send returns a local task handle. Suspension releases
coordinator locks. Resume checks the original context and remaining budget.
Cancellation before a durable decision discards private work. Cancellation
after a decision retrieves the receipt. Resolve an uncertain outcome by
operation identifier before retrying. Never replay a write on a lost reply.

The [currency contract](currency-contract-v1.md) supplies the oracle.
`amount.read` takes unit and returns GBP and 1250 minor units. `amount.replace`
accepts GBP and 1500 minor units and returns unit. The receipt belongs to the
coordinator. A generic client can edit the record using its descriptor alone.
Supplying EUR, reusing the previous revision or omitting the write grant leaves
the original head intact. Conversion to EUR is a presentation and adds no
mutation selector.

### 3.1. A rejected call from the browser

Suppose the browser displays a replacement form for an amount at revision R and
generation G. Another editor commits a new amount while the form is open. An
authorized Apply still names R. The coordinator rejects the stale head and
returns a conflict. The browser can offer a fresh read only under current
authority. If G has also retired, reject the old grant before revealing whether
the amount changed. Reopening the form cannot silently reuse the edit against
the new head.

Keep diagnostic reason codes stable across engines. Count calls, denials,
conflicts and discarded late completions by operation class. Bound trace events
to the existing runtime audit fields. Exclude source, argument values, grant
material and project paths from logs and metric labels.

## 4. Replace behaviour safely

The activation record and the ordered publication decision must share a durable
serialization point. The current object store needs an explicit extension for
this record. Keep executable bytes in immutable, verified local storage. Store
a digest in the decision. A missing artefact after restart makes the binding
unavailable. Never select an older binary silently.

```mermaid
sequenceDiagram
    participant W as Workbench
    participant C as Coordinator
    participant B as Broker
    participant P as Provider
    W->>C: Stage candidate against active generation G
    C->>P: Check descriptors and run isolated examples
    P-->>C: Candidate result
    alt Checks fail or G has changed
        C-->>W: Keep active binding and report reason
    else Checks pass and author approves
        C->>B: Pause admission for affected binding
        C->>C: Decide activation at fresh generation H
        C->>B: Install H and retire grants for G
        B-->>W: Refresh affected views under fresh grants
    end
```

*Figure 1. A successful cutover fences both admission and publication.*

Stage outside the active registry. Check provider ownership, protocol
compatibility, schema, required imports, dependencies and tests in isolation.
Show the affected documents and permission changes only within the author's
visibility. Require authority over the entire affected binding. Never infer it
from permission to edit one amount.

At cutover, compare the expected generation under the same ordering rule as
object commits. A commit ordered first remains valid. A prepared write ordered
after retirement must abort. Fence new admission only during the decision and
installation. Do not wait for arbitrary provider code while holding the fence.
In-flight calls may finish privately on pinned code. Suppress old results,
revoke old grants and release retired code after its last frame exits or its
worker reaches the cleanup deadline.

| Interruption                                 | Recovery                                                                      |
| -------------------------------------------- | ----------------------------------------------------------------------------- |
| Failed checks or cancelled staging           | Discard the candidate and keep the old route                                  |
| Concurrent activation wins                   | Reject the stale candidate and require inspection of the winner               |
| Crash before durable decision                | Restore the prior binding without its old session grants                      |
| Crash after decision but before installation | Keep admission closed until the selected artefact is verified and installed   |
| New implementation fails after activation    | Offer explicit rollback to a compatible digest under another fresh generation |

Re-read affected presentations using new grants. Preserve denied, stale and
broken states under
[ADR 0005](adrs/adr-0005-expose-live-relationship-state-explicitly.md). Undoing
a document edit changes object history. Rolling back code changes the binding.
Neither operation restores a grant.

## 5. Compatibility and migrations

For the first experiment require exact protocol and payload compatibility. A
later minor protocol revision may add a selector after negotiation. Changing an
existing selector's type, effects or required authority needs a new major
version and explicit client opt-in. A binding that cannot serve a requested
version reports it unavailable.

Keep schema changes out of ordinary live replacement. A migration needs a
separate reviewed plan, an immutable recovery snapshot and explicit approval.
Validate the old schema, preserve unknown bytes and links, and prepare new
revisions for the complete affected set. Commit them with the binding decision
or reject the migration if the coordinator cannot fit the set in one
transaction. A failed migration leaves old data readable. Allow rollback only
with a verified reverse migration or a compatible reader. Never discard
intervening edits to restore an earlier snapshot.

## 6. Evidence before promotion

Generate call sequences against Rust and interpreted adapters. Compare
receipts, stored bytes, observed values and failure categories using an
independent history of accepted decisions. Include invalid encodings and
well-formed calls with precisely one missing prerequisite. A rejected call must
leave both the provider entry count and committed head unchanged when rejection
precedes dispatch.

Use Stateright to interleave two callers, two candidate implementations, one
receiver, a pending write, cancellation, revocation and restart. Track the
durable winner separately from the installed route. Check that each exposed
result belongs to the authorized generation, at most one candidate wins for a
given predecessor and recovery never mixes a new schema with old code.
Demonstrate counterexamples with the generation check and recovery fence
independently removed. Exercise real process termination on both sides of the
decision. A finite model cannot establish filesystem durability or termination
of arbitrary guest code.
