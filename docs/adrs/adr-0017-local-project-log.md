# ADR 0017. Retain portable project records behind one durable decision

## Status

Accepted.

## Date

2026-12-12.

## Context and problem statement

A project can be reopened without the provider that created a document.
Reconstructing a document from known fields would discard future metadata.
Publishing related updates to two files can expose a partial edit.

## Decision drivers

Preserve exact bytes and unknown relationships. Reuse the checked history
transition. Provide one restart decision for every local participant.

## Decision statement

Use a bounded versioned JSON record per transaction with separate envelopes and
base64 payloads. Keep the original bytes and index decoded revisions. Re-export
records in publication order. The coordinator supplies portable provider data
only. Keep authorizations and local paths outside that data.

Use redb for a private local database. It accepts an already opened file,
provides snapshot reads and commits changes to multiple tables together. Stage
a candidate before acknowledgement. Publish only after checking the current
generation, the expected revisions and authorization. Retain a durable outcome
for retries. Discard unpublished work on restart.

## Options considered

A file per object needs an additional commit journal and recovery protocol.
Storing only the latest decoded value would lose revision ancestry and
uninterpreted metadata. A bounded append log keeps replay straightforward for
the initial exercise.

## Decision outcome

[ADR 0014](adr-0014-separate-object-identity-from-presentation.md) governs
identity. [ADR 0015](adr-0015-publish-one-transaction-decision.md) governs the
single durable decision. Shared projects and compaction remain open.

## Supporting evidence

The [workspace plan](../execplans/hosted-object-workspace.md) specifies round
trips and process interruption checks.

## Consequences

The bounded history can fill. Return a capacity error before publishing and
leave the existing project exportable. Replay work grows with log length.
