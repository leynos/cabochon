# Architectural decision record (ADR) 0015: Publish one transaction decision

## Status

Accepted on 2026-12-12 for the bounded protocol in roadmap 1.2.2.

## Date

2026-12-12.

## Context and problem statement

An edit can change a note and its embedded table together. A crash after one
provider has written its candidate must never expose half of the edit. The
authority and mutation rules of
[ADR 0003](adr-0003-separate-discovery-authority-and-mutation.md) apply before
dispatch and again before publication.

## Decision drivers

- Keep every observable snapshot coherent across providers and restarts.
- Reject stale reads and expired authority before committing.
- Preserve the committed decision through interrupted cleanup and retries.
- Keep recovery possible while a provider is unavailable.

## Decision statement

Stage immutable candidate revisions and publish the complete set through one
atomic durable coordinator decision. Resolve reads against a pinned decision
snapshot. Require storage to provide an atomic, durable conditional write for
the decision and to retain all bytes referenced by that decision.

## Options considered

- Updating provider heads independently permits a mixed snapshot during
  normal execution and after a crash.
- Compensating after a partial write cannot undo a reader's observation.
- A common decision adds storage and recovery work. It makes publication
  independent of the order of provider acknowledgement.

## Decision outcome

### Prepare and decide

1. Allocate a fresh transaction identifier. Record the subject, complete
   expected read set, affected objects, participating providers, proposed
   revision tokens, undo references and required authorization checks. Never
   journal reusable grant handles. Reject an unsupported participant before
   mutation. Serialize conflicting decisions in the coordinator.
2. Each provider validates and prepares privately. Record immutable bytes and
   the matching transaction and revision durably before acknowledging. Repeated
   preparation of identical content is idempotent. Reject a mismatch under an
   existing identifier. Readers still see the old heads.
3. Check every expected revision and every grant again in the publication
   operation. With all prepares present, atomically compare the read set and
   record the complete commit decision. Any failed prerequisite or cancellation
   before that point selects abort. A decision cannot change. An ambiguous
   acknowledgement requires reading the durable decision by identifier before
   reporting success or retrying.
4. On commit, resolve each object through its committed candidate until the
   corresponding head has been installed. Each installation must be durable
   before releasing that candidate. On abort, discard all candidates without
   touching visible heads. Cleanup may be repeated after a crash. Retain the
   decision and versions while readers, retained history or retries need them.

### Recovery

After runtime loss, fence outstanding requests and reload the journal before
serving reads. Abort undecided work. Resume installing committed revisions or
discarding aborted candidates. A provider crash may erase its volatile state.
It must leave prepared bytes accessible in coordinator-controlled storage. Keep
missing or inconsistent committed data in an explicit recovery state. Never
substitute an older value for only one member of a committed set.

A client retry uses the recorded outcome. Undo requires a new authorized
transaction and fresh revisions under
[ADR 0014](adr-0014-separate-object-identity-from-presentation.md). The
coordinator releases a failed transaction's live invocation handles. Recovery
executes only the recorded decision and cannot authorize new work.

## Supporting evidence

The [bounded recovery model](../../crates/cabochon-runtime/tests/recovery.rs)
represents a single transaction across two objects and two providers. Each
object has one old and one proposed generation. The model explores independent
prepare, decision, materialization, crash, restart and invalidation actions.
The observable head for each object is checked against the decision. Negative
controls must expose an early head installation and a lost prepare.

The finite state space has 64 preparing, 128 aborted and 64 committed states.
The two providers each have four local states per phase, combining availability
with staging or installation. The runtime can be up or down. Preparation can be
invalidated and cannot follow recovery. Aborted work can be invalidated or
current and can precede or follow recovery. Committed work has passed the final
check and can precede or follow recovery.

## Consequences

An adapter must demonstrate durable staging, atomic decision publication,
snapshot reads and idempotent recovery through fault injection before it can
claim this contract. The finite model checks safety under these premises. It
cannot establish the persistence properties of a storage engine or progress
during permanent provider loss.
