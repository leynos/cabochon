# Architectural decision record (ADR) 0009: Use integer geometry and fixed-point transforms

## Status

Proposed.

## Date

2026-12-12.

## Context and problem statement

The same page must place a control and its hit region consistently on display,
in a thumbnail and on paper. Independently rounding a decimal length in each
adapter can move a boundary by one pixel. A negative translation can expose
this difference even when all dimensions are positive.

## Decision drivers

- Preserve physical dimensions across interchange.
- Reject out-of-range input before layout.
- Make clipping, damage and hit testing independently verifiable.

## Decision statement

For device-independent scenes, use signed English Metric Units (EMU) within the
inclusive range ±2^47 and signed 16.16 linear coefficients so that each adapter
receives the same resolved geometry. Use 128-bit intermediates and floor signed
fixed-point products. Reject a transformed coordinate outside the domain. Round
damage outwards at the device boundary.

## Options considered

- Floating-point layout would require a tolerance policy in every geometric
  predicate, including edge membership.
- Integer pixels tie a page to one resolution.
- Integer EMU represent whole points, millimetres and reference pixels
  exactly. Some decimal inputs require rejection.

## Decision outcome

One inch equals 914,400 EMU, one point 12,700, one millimetre 36,000 and one 96
dpi reference pixel 9,525. The canonical text representation is a signed
integer followed by `emu`. For example, `10.5pt` becomes `133350emu`. A
fraction of one EMU has no representation.

## Supporting evidence

[The Lapidary plan](../execplans/1-0-3-lapidary-scene-contract.md) defines the
conversion, overflow, transform and snapping obligations. Its verified kernels
establish them for the production code.

Acceptance also needs cross-target evidence that rendered outputs agree. The
[Burin plan](../execplans/1-0-4-burin-output-contract.md) produces that
evidence, so this record stays proposed until that plan accepts it.

## Consequences

Presentation authors must handle conversion failures. Scene readers cannot
silently round unsupported decimal precision. Renderers must share the device
mapping and restrict floating-point conversion to their adapters.
