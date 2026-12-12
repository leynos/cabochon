# ADR 0020. Bind behaviour through object protocols

## Status

Proposed. Evaluate with
[roadmap step 7.1](../roadmap.md#71-inspect-and-invoke-a-rust-object).

## Date

2026-12-12.

## Context and problem statement

[ADR 0004](adr-0004-require-interoperable-authoring-paths.md) requires
interoperable authoring paths.
[ADR 0016](adr-0016-start-with-compact-currency-declarations.md) selects the
currency entry path and keeps comparison languages in tests. A live editor must
be able to change a method while a document still refers to its receiver. The
existing declaration says what a method accepts. The host currently supplies
the implementation at each dispatch.

## Decision drivers

- Keep object identity, document placements and storage independent of code.
- Give a beginner an immediate result and a Rust author a typed interface.
- Preserve the same denial, transaction and recovery rules in every engine.
- Permit an installed application to run without development tools.

## Options considered

| Approach                                     | Benefit                                              | Cost                                                                     |
| -------------------------------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------ |
| Share native object layouts                  | Direct calls inside one build                        | Couples languages and upgrades to compiler layout and ownership          |
| Put one interpreter in charge of all objects | One debugger and uniform evaluation                  | Requires that engine for Rust applications and persisted behaviour       |
| Bind typed protocols through the broker      | Independent languages and implementation replacement | Requires explicit value conversion, source mapping and generation checks |

## Proposed direction

Prototype the third option. Keep a stable provider contract and a replaceable
implementation behind the runtime broker. Pin a binding generation for every
invocation. Serialize changes of generation with publication. The
[object protocol](../object-protocol-design.md) specifies the observable
contract. The [workbench](../developer-workbench-design.md) consumes it and the
[language toolkit](../language-toolkit-design.md)
adapts languages to it.

Keep compact declarations and direct Rust usable throughout. Introducing an
executable language into a supported product needs a separate decision after
the experiments. This proposal changes no accepted ADR.

## Outstanding decisions

Before accepting this boundary, show that a generic client can discover and
invoke the Rust currency provider, reject an unauthorized replacement before
entry and replace a test implementation without changing a placement. Repeat
with the experimental binding and a crash at activation. Reject the approach if
any client has to know the provider's private representation or if an old grant
can publish against a new generation.

Record the isolation mechanism before executing third-party code. Decide
language syntax, binary interchange and optional compilation independently,
using the evidence gates in steps 7.6–7.9.
