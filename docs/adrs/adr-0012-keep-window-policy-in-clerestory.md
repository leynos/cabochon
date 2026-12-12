# ADR 0012. Keep window policy in Clerestory

## Status

Accepted.

## Date

2026-12-12.

## Context and problem statement

A resource-defined application must preserve focus, shortcuts, modality and
accessible names when the host changes. Native GTK menus would introduce
another toolkit and a second routing path on Linux.

## Decision drivers

Preserve application portability, a single rendering path and observable
keyboard behaviour across shells.

## Decision statement

Clerestory owns the ordered controls for each window, menu navigation, modal
focus and responder selection. Derive those controls from Escutcheon. The
application supplies command state and content. Drive both the reference shell
and the hosted adapter through typed events. Keep native identifiers, buffers
and platform input conversion inside the adapter. Use Lapidary scenes for both
furniture and content, with Burin at the presentation boundary.

## Options considered

Using native widgets would delegate keyboard conventions to different toolkits.
Rendering a second widget tree with another graphics engine would also
duplicate text measurement and damage handling.

## Decision outcome

Use the same event contract in the reference shell and on Wayland. Keep the
command chain in the session and deliver each accepted command once.

## Supporting evidence

The [application plan](../execplans/1-0-1-clerestory-application-contract.md)
defines focus, modal, routing and hosted checks for this decision.

## Consequences

Headless tests can observe the same dispatch decisions as a desktop user.
Clerestory must implement keyboard and accessibility conventions explicitly. A
compositor smoke test remains necessary to check native presentation.
