# Architectural decision record (ADR) 0010: Compile application resources

## Status

Proposed.

## Date

2026-12-12.

## Context and problem statement

Application authors need to change labels and command surfaces without
rebuilding Rust. A host must identify invalid references before routing input.
Embedded and directory bundles need the same interpretation.

## Decision drivers

Ordered menus, nested controls, translator-owned messages and located errors
must survive changes of shell.

## Decision statement

Use [KDL 2](https://kdl.dev/spec/) for structure,
[Fluent](https://projectfluent.org/fluent/guide/) for messages and a bounded
SVG subset for icon paths. Compile to owned resource types. Use one
application-wide shortcut namespace and reject conflicts.

## Options considered

TOML represents ordered layout trees awkwardly. A toolkit's native markup would
expose that toolkit's widget model to every application author.

## Decision outcome

Keep resource parsing separate from shell adaptation, drawing and authority.
The resource checker and hosted application share compilation.

## Supporting evidence

The [resource plan](../execplans/1-0-2-escutcheon-resource-format.md) defines
the reference, localization, icon and fixture checks.

## Consequences

Schema version 1 rejects unknown controls. The format is for application
resources. Persisted user objects retain their separate preservation rules.
