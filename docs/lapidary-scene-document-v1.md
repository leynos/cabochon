# Lapidary scene document version 1

This format exchanges a retained page between implementations. It carries
drawing intent and has no persistence, authority or object identity semantics.
An
[executable sample](../crates/cabochon-substrate-testkit/tests/snapshots/document__canonical_exchange.snap)
shows the compact JSON on the last line.

## Envelope and coordinates

Encode one UTF-8 JSON object with integer `version` equal to 1 and a `scene`
page. The reader limits input to 128 MiB. A different unsigned 32-bit version
reports `UnsupportedVersion`. Emit each field once, with exact case. Use `null`
for absent optional values. All numbers are integers.

A point is an array of x and y in English Metric Units (EMU). One inch equals
914,400 EMU. Both coordinates lie between −2^47 and 2^47 inclusive. Right and
down are positive. A rectangle is an array containing its included minimum
point and excluded maximum point. Both extents must be positive.

A transform is an array containing the four signed 32-bit coefficients
`[xx,xy,yx,yy]` as one array, followed by a translation point. Divide each
coefficient by 65,536. The determinant must be non-zero. Identity is
`[[65536,0,0,65536],[0,0]]`.

## Page and resources

The page contains six fields.

- `media` is the page rectangle.
- `output` is `"Screen"`, `"Document"` or an object with one key `Print`
  whose value is an array of trim and bleed rectangles. Media encloses bleed,
  which encloses trim.
- `colour` is `"Perceptual"` or `"RelativeColorimetric"`.
- `layers` lists objects with `id`, string `name` and Boolean `visible` and
  `printable` fields.
- `images` lists objects with `id`, `png` (standard padded base64), `pixels`
  (positive unsigned 32-bit width and height), `size` (positive physical width
  and height in EMU) and `digest` (32 SHA-256 bytes in an array). Interchange
  preserves declarations. Verify the digest and dimensions against the encoded
  file when decoding the raster.
- `root` is a group object.

All identifiers are unsigned 32-bit integers. Each page has separate tables for
layers, images and nodes. Each identifier must be unique within its table, and
all references must resolve locally. Each embedding starts a fresh page
namespace. The
[structural limits](cabochon-design.md#83-lapidary-virtual-device-interface)
apply across the expanded document.

## Groups and ordered children

A group has `id`, `layer`, `transform`, optional rectangle `clip`, optional
`annotation` and a `children` array in back-to-front order. Each child is an
object with one of the following keys. Array positions below are significant.

- `Group` contains another group object.
- `Shape` contains an array of node identifier, layer identifier, path and
  paint.
- `Text` contains an array of node identifier, layer identifier, baseline
  point, run and optional annotation.
- `Image` contains an array of node identifier, layer identifier, image
  identifier and destination rectangle.
- `HitRegion` contains an array of node identifier, layer identifier,
  interaction token (unsigned 32-bit integer) and path.
- `Subscene` contains an array of node identifier, layer identifier, opaque
  origin (an array of at most 64 bytes), transform, optional clip rectangle and
  embedded page without an envelope. Count each placement’s origin bytes
  towards the expanded scene’s 16 MiB limit.

## Drawing values

An annotation contains `role` and string `label`. Roles are `Group`, `Text`,
`Heading`, `Link` and `Figure`. A run contains strings `text`, `family` and
`language`, positive EMU `size`, `direction` (`Ltr` or `Rtl`) and `ink`. All
inks are arrays of four unsigned 16-bit channels in unpremultiplied sRGB order,
red, green, blue and alpha.

A path has `rule` (`NonZero` or `EvenOdd`) and an ordered `segments` array.
Start each contour with a `Move` object containing one point. A `Line` object
contains its endpoint. A `Quadratic` or `Cubic` object contains an array of one
or two control points followed by the endpoint. The string `"Close"` ends the
contour. Start a new contour before drawing again.

Paint contains optional ink `fill` and optional `stroke`. A stroke contains
`ink`, positive EMU `width`, `cap` (`Butt`, `Round` or `Square`), `join`
(`Mitre`, `Round` or `Bevel`) and `mitre`, a signed 16.16 limit of at least one
(raw value 65,536).
