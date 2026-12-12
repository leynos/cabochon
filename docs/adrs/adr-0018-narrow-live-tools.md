# ADR 0018. Narrow the next slice to explicit scalar tools

## Status

Accepted for the bounded engineering exercise.

## Date

2026-12-12.

## Context and problem statement

The knowledge workspace must demonstrate value to an individual before
expanding its scope. The initial test asks whether a person can keep the same
note open across specialized edits without losing references.

## Decision drivers

Preserve editable content, show failures and avoid invisible dependencies. A
working round trip cannot establish that switching applications is faster or
easier than editing within an existing vault.

## Decision statement

Narrow phase 4 to an explicit formula over selected scalar addresses. Require a
visible refresh outcome and fresh authorization. Keep evaluation local. Defer
background refresh, broad tool automation and product rollout until an
individual comparison is available.

## Options considered

Stopping would leave the observed application switches unaddressed. Expanding
to arbitrary automation would exceed the evidence. A contextual formula is a
small way to test whether a switch can be avoided.

## Decision outcome

The [workflow exercise](../knowledge-workflows.md) demonstrated identity
continuity and recovery across all four tasks, with eight context changes.
These results support testing a tool at the point of use. No configured
Obsidian installation or participant observation was available. Relative
individual value remains an open evaluation question.

## Supporting evidence

The [process fixture](../../crates/cabochon-workspace/tests/notes/evaluation.rs)
checks the final content, placement identities and aggregate observations. The
comparison protocol records its limits and the external reference paths.
