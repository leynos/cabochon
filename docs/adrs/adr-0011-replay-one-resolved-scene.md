# Architectural decision record (ADR) 0011: Replay one resolved scene

## Status

Accepted.

## Date

2026-12-12.

## Context and problem statement

A note can contain several placements of one object. Its thumbnail, display and
printed page must preserve each placement, clip and reading order. Font
discovery on the output device can otherwise change line metrics or split a
combining sequence after the application has chosen insertion points.

## Decision drivers

- Keep object providers independent of output libraries.
- Keep coordinates and face selection stable across output targets.
- Identify the placement responsible for a failed export.

## Decision statement

Resolve once per output intent with an explicitly populated text adapter. Each
Burin workstation takes an immutable snapshot and a typed request. Keep Vello
inside the software backend. Use the same backend for thumbnails and raster
exports. Preserve logical strings and face bytes for vector and accessibility
output. A failed operation discards its unpublished frame.

## Options considered

- Reshaping at each destination lets host font discovery alter carets.
- Treating the raster buffer as the source loses logical text and paths.
- Retaining the display list requires a font and image budget but preserves
  both geometry and source identity.

## Decision outcome

Use the retained display list for each output intent. A screen-only guide
remains selectable in the document and disappears from the hard copy.

## Supporting evidence

The [raster tests](../../crates/cabochon-burin/tests/output.rs) decode a
translated and clipped square at two resolutions. The
[shaping cases](../../crates/cabochon-burin/tests/shaping.rs) exercise
fallback, missing coverage, visual order and caret boundaries. The
[generated pages](../../crates/cabochon-substrate-testkit/tests/pdf/generated.rs)
compare eight workstations against one source, including PDF and print
read-back, filtered layers, rotated clips and mixed-script baselines.

## Consequences

Callers supply licensed faces and choose a device mapping. Surface and decoded
image allocations have separate limits. A large export may need a future tiled
workstation. No workstation acquires object mutation rights.
