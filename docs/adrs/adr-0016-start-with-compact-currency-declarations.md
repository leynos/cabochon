# Architectural decision record (ADR) 0016: Start with compact currency declarations

## Status

Accepted on 2026-12-12 for the currency exercise. Support compact selector
declarations and direct Rust over one provider contract.

## Date

2026-12-12.

## Context and problem statement

[ADR 0004](adr-0004-require-interoperable-authoring-paths.md) requires an
accessible entry point alongside direct Rust. The first exercise must display
two amounts, edit the source and reopen a placement with its identity intact.
It needs no arbitrary user computation.

## Decision drivers

- Minimize new concepts before the first visible result.
- Preserve permissions, revisions and live references across bindings.
- Provide meaningful diagnostics and a path to native implementations.

## Decision statement

Use the compact declaration for the initial exercise. Keep direct Rust for
custom selectors and integrations. Both paths target the same broker and the
same stored representation. Restrict the comparison languages to tests.

## Options considered

- Direct Rust gives full access to Rust libraries and typed registration. Its
  example introduces imports, function syntax and vector construction before
  the author can see a result. It remains the systems path.
- Compact declarations infer the two signatures from the read and write
  roles. Five source lines describe the provider, selectors and views. The
  restricted grammar cannot express arbitrary method bodies.
- Objective Rust exposes both signatures explicitly. Its six lines require
  knowledge of method and argument syntax without adding a capability used by
  the example.
- Rhai composes two traits and can customize both methods. Its 14 lines add
  method handles and runtime errors. Supporting an interpreter for this first
  task would add operational limits without improving the measured outcome.

## Decision outcome

An author starts with the provider name and base, names the read and write
selectors and adds views with rational rates. To move to Rust, transfer those
same names and rates to typed registrations and presentation definitions.
Replace the method implementation behind the existing binding. Keep the source
and placement identifiers, payload, history and grant checks intact. Reissue
grants on rebinding. Exercise the same provider kit before activation.

## Supporting evidence

The [comparison](../currency-contract-v1.md) records source sizes, diagnostics
and reproduction commands. With the supplied host, every route took one file
and one command to display GBP 12.50 and EUR 15.00. The same placement then
displayed EUR 18.00. The
[cross-binding tests](../../crates/cabochon-runtime/tests/authoring/) check
Rust to declaration and Rust to Rhai transitions. Invalid declarations give
byte offsets. Missing dynamic methods fail at load time.

## Consequences

The comparison measures source and operations, with no participant timings or
preference data. Reconsider the choice if developers struggle to locate errors
or need custom computations before the first successful presentation. The
production loader must accept external declarations without requiring a Rust
rebuild. The test host uses static sources. Durable storage and rendered
interaction remain separate acceptance gates.
