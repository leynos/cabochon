# Migration guide: v0.1.0 to v0.2.0

## Who should read this

This guide covers the proposed next minor release. Workspace components that
exchange, draw or interact with retained pages can adopt Lapidary. Existing
callers need no changes.

## Impact at a glance

| Change                                    | Obligation |
| ----------------------------------------- | ---------- |
| Exchange a page as version 1 JSON         | Optional   |
| Store lengths as exact physical units     | Optional   |
| Resolve a scene for paint and interaction | Optional   |
| Map resolved geometry to a device or page | Optional   |

## 1. Exchange a page

Follow the [scene exchange example](users-guide.md#exchange-a-lapidary-scene)
to encode and decode a page. Keep persisted application documents separate.
When a newer producer sends version 2, the reader reports
`unsupported scene version 2`. Request a
[version 1 document](lapidary-scene-document-v1.md) from that producer.

## 2. Adopt physical lengths

Replace floating-point or pixel lengths with `Emu` when building a scene. Use
the [unit table](users-guide.md#give-lengths-physical-units) to choose a
constructor. Inputs that are not a whole number of EMU now fail instead of
rounding, so decide how to report `InexactLength` to an author.

## 3. Resolve instead of walking the tree

Call `resolve` once for each edit and share the snapshot between painting,
[hit testing](users-guide.md#hit-regions) and
[accessible content](users-guide.md#accessible-content). Do not compute clips
or painting order separately. A second calculation can disagree with the
snapshot at a [rounded clip edge](users-guide.md#clipping).

## 4. Convert at the output boundary

Use
[`DeviceMapping` or `PageMapping`](users-guide.md#map-a-scene-to-a-display-or-page)
for the final conversion. Keep scene coordinates in EMU until then. Apply the
antialiasing margin once, through `dilated_by_one`.

## Migration checklist

- [ ] If adopting scene exchange, round-trip a representative page and check
  that the receiver handles unsupported versions.
- [ ] If adopting physical lengths, test an inexact and an out-of-range input.
- [ ] If adopting resolution, check a click on overlapping regions and outside a
  clip, and confirm that every interactive shape has a hit region.
- [ ] If printing, check that items excluded from paper are absent.
- [ ] If adopting device mapping, check repainting at 125% scale with the
  antialiasing margin.
