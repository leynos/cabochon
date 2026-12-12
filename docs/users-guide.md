# User Guide

This guide explains how to use the generated Cabochon project after rendering
it from the template.

## Exchange a Lapidary scene

Use `cabochon_lapidary::SceneDocument` to exchange a page between workspace
components. For example, export a square page and read it back.

```rust
use cabochon_lapidary::{Emu, Point, Rect, SceneDocument, scene::Scene};

fn round_trip() -> Result<Scene, Box<dyn std::error::Error>> {
    let side = Emu::from_points(72)?;
    let page = Rect::new(Point::ORIGIN, Point { x: side, y: side })?;
    let encoded = SceneDocument::encode(&Scene::blank(page))?;
    Ok(SceneDocument::decode(&encoded)?)
}
```

Handle `SceneEncodeError::Invalid` by correcting the source scene.
`SceneEncodeError::Serialization` indicates a writer failure. On import,
`SceneDocument::decode` rejects inputs over 128 MiB with
`SceneDecodeError::TooLarge`. It reads the envelope first and reports
`UnsupportedVersion` for an unknown version. Check the
[version 1 format](lapidary-scene-document-v1.md) for `Malformed` input. For
`Invalid`, correct the references or dimensions identified by the underlying
scene error. Save application data separately from this exchange format.

## Give lengths physical units

Construct a length from whole units, or parse decimal text with a unit suffix.
Lapidary stores lengths as whole English Metric Units (EMU), with 914,400 to
the inch, and never rounds an input.

| Text suffix | Unit                   | Constructor                  | EMU per unit |
| ----------- | ---------------------- | ---------------------------- | ------------ |
| `pt`        | Point                  | `Emu::from_points`           | 12,700       |
| `mm`        | Millimetre             | `Emu::from_millimetres`      | 36,000       |
| `in`        | Inch                   | `Emu::from_inches`           | 914,400      |
| `px`        | 96 dpi reference pixel | `Emu::from_reference_pixels` | 9,525        |
| `emu`       | EMU, integers only     | `Emu::from_emu`              | 1            |

`Emu::parse("10.5pt")` returns 133,350 EMU. Handle three failures:

- `InvalidSyntax`: add the missing digits or unit. Suffixes are lower case, and
  spaces are not accepted.
- `InexactLength`: choose a value that is a whole number of EMU. For example,
  `0.01px` is 95.25 EMU.
- `LengthOutOfRange`: stay within ±2^47 EMU, about 3,900 kilometres.

## Resolve a scene for display and interaction

Call `resolve` with a scene and a text layout service. The result is an
immutable snapshot that display, export and pointer handling can share.

```rust
use cabochon_lapidary::{Emu, HitPath, Point, ResolveError, TextLayout, resolve};
use cabochon_lapidary::scene::Scene;

fn click(
    scene: &Scene,
    layout: &dyn TextLayout,
    x: Emu,
    y: Emu,
) -> Result<Option<HitPath>, ResolveError> {
    let snapshot = resolve(scene, layout)?;
    for item in snapshot.items() {
        // Paint item.content with item.transform inside item.clip.
        let _ = (&item.content, item.transform, &item.clip);
    }
    Ok(snapshot.hit_test(Point { x, y }))
}
```

Resolution either succeeds completely or returns a `ResolveError`:

- `Invalid`: correct the reference, dimension or limit named by the scene error.
- `Geometry`: reduce a transform or coordinate that leaves the EMU range.
- `TextLayout`: supply a font that covers the text.
- `Limit`: simplify the curves or text. One resolution allows 262,144 hit
  vertices and 262,144 glyphs across all embedded scenes.

### Paint items and groups

`items()` lists paint operations from back to front. Each item carries its
local content, its transform to page coordinates, its clip and a `path` of node
identifiers. Use the path to tell apart two placements of the same embedded
scene.

`bounds` is a conservative ink extent before clipping, or `None` for an item
without ink, such as an empty text run. `groups()` lists each group with the
range of items it contains and the union of their bounds. Use the retained
faces from `fonts()` when painting glyphs.

### Hit regions

Use `hit_test` to deliver a click. It returns the frontmost region that covers
the point. Use `hit_test_all` to cycle through overlapping regions, frontmost
first. Later siblings lie in front of earlier ones. Hit regions are invisible,
and paint never blocks a hit, so give each interactive shape its own region.

A region includes its left and top edges and excludes its right and bottom
edges. Two adjacent buttons therefore never both claim a point on their shared
edge. The `FillRule` decides whether a hole in a path receives hits.

### Clipping

A clip limits both paint and hits. An item is visible only inside the page, all
clips on its enclosing groups and placements, and the media box of each scene
that embeds it.

Clip corners round to whole EMU after transformation:

- Scales, reflections and quarter turns round outwards. Adjacent clips leave no
  gap and overlap by at most one EMU.
- Under rotation or shear, an edge moves by less than two EMU on each axis.

Paint and hits always use the same rounded clip. Where two clips overlap, the
frontmost region receives the hit. One EMU is about 1/9,500 of a reference
pixel, so do not rely on which side of a transformed clip edge a single EMU
falls.

### Layers and print

Each node belongs to a layer. For `OutputIntent::Print`, resolution keeps the
layers marked `printable`. For screen and document output, it keeps the layers
marked `visible`. A hidden group hides its descendants. The outermost scene's
intent applies to every embedded scene.

An item on a visible layer that is excluded from paper, or inside such a group,
has `printable` set to `false`. Skip those items when producing a printed page
from a screen snapshot.

### Accessible content

`accessibility_nodes()` returns one node for each text run and each annotated
group, nested in painting order. A text run without an annotation has the
`Text` role and its own text as its name. Add an `Annotation` to a group or run
to supply another role or name. Hit regions and images have no accessible node
of their own, so place them inside an annotated group with a descriptive label.
The bounds match the painted content before clipping.

### Repaint after an edit

Resolve the edited scene, then call `damage` with the old and new snapshots.
Repaint every returned rectangle. Paint outside them is unchanged. The regions
can overlap, and an unchanged scene returns none. Changing the media box, the
output intent, the colour intent or the bytes of a font in use damages the
whole page.

## Map a scene to a display or page

Create a `DeviceMapping` from the scene point at the top left of the surface
and a `Scale120`. Scale 120 is 100%, 150 is 125% and 240 is 200%. Zero is
rejected.

```rust
use cabochon_lapidary::{DeviceMapping, PixelRect, Point, Rect, Scale120};

fn repaint(region: Rect, steps: u32) -> Option<PixelRect> {
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale: Scale120::new(steps)?,
    };
    Some(mapping.snap_out(region).dilated_by_one())
}
```

- `snap_out` returns the pixels that a rectangle touches. Add
  `dilated_by_one()` when the renderer uses antialiasing.
- `scene_to_device` gives an exact pixel position. For a pointer, pass
  `DevicePoint::from_pixels` to `device_to_scene` and use the result with
  `hit_test`.
- `to_backend_units` gives renderer coordinates in 1/256 pixel. For a page, use
  `PageMapping::to_page_units`, which gives 1/256 point at any display scale.

Both unit conversions return `GeometryOutOfRange` at 65,536 pixels or points
from the origin. Cull or move content beyond that distance.

## Generated Tooling

Generated projects use the Rust 2024 edition and require Rust 1.85 or later,
with strict lint settings and documented starter code. The published library
declares `rust-version = "1.85"`, and CI checks it with that minimum supported
Rust version. The pinned nightly in `rust-toolchain.toml` supplies repository
development tooling. Library projects render `src/lib.rs`. Application projects
render `src/main.rs`, `src/lib.rs`, release automation, and
`[package.metadata.binstall]` metadata for binary installation. The starter
application prints `Hello from Cabochon!` followed by a newline when run.

Bare development Cargo commands and standard Make build, test and typecheck
targets use LLVM (the default) and the parallel `rustc` frontend
(`-Zthreads=8`). On Linux, they link with the pinned `mold` binary. The Rustdoc
and Clippy parts of `make lint` use the same standard; Whitaker uses its
installer-managed toolchain.

Coverage uses LLVM and `lld`, while `make release` uses stable Cargo and the
production linker. Neither adds the development frontend or linker flags. See
the developer guide for local build-tool installation and routing details.

## Makefile Targets

The generated `Makefile` exposes these public targets:

- `make all` runs formatting checks, Markdown lint, spelling, Rust lint, tests,
  and the workflow contract check below in order.
- `make check-fmt` verifies Rust formatting.
- `make lint` runs rustdoc, Clippy, and Whitaker with warnings denied.
- `make test` runs `cargo nextest run` when cargo-nextest is installed and
  falls back to `cargo test` otherwise. All projects also run doctests.
- `make warm-test-builds` fetches and compiles the dependencies of builds that
  tests start. `make test` and `make coverage` do this first.
- `make build` builds the debug target.
- `make release` builds the release target.
- `make coverage` writes `lcov.info` using `cargo llvm-cov` and `lld`.
- `make audit` derives the Rust workspace root with `cargo metadata` and runs
  `cargo audit` once from that root.
- `make test-workflow-contracts` runs the shared CV-005 CodeScene contract
  (`cv005-contracts check`, pinned in the Makefile) over the repository's
  workflows. It needs `uv`, which fetches Python 3.13 itself.
- `make markdownlint` checks Markdown files.
- `make spelling` regenerates the spelling configuration and checks source and
  prose with the pinned builder.
- `make nixie` validates Mermaid diagrams.

Install `clang`, `lld`, `mold`, `python3`, and `cargo-audit` before running the
full generated workflow locally on Linux. See the developer guide for the local
build-tooling installs beyond these.

## Compare screen, clipboard and print output

With the repository toolchain installed, choose a dedicated output directory.
The example creates the directory and replaces its named output files.

```sh
cargo run -p cabochon-burin --example render_all -- --out target/burin
```

Open `content.pdf` and `content.png` to compare the rotated bilingual label,
two-tone swatch and clipped bar. The example also writes `thumbnail.png`,
`content-print.pdf`, `accessibility.json`, `hit-map.json` and a `clipboard`
directory containing a PDF, PNG and geometry. The 240 by 160 screen buffer in
`interactive.rgba` contains premultiplied red, green, blue and alpha bytes in
row order. The example leaves the system clipboard and printer untouched. If
writing fails, correct the directory permissions or available space and repeat
the command to replace any partial output.

## Validate application resources

Check the [example bundle](escutcheon-v1.md) from the repository root.

```sh
cargo run -p cabochon-escutcheon --bin escutcheon-check -- \
  crates/cabochon-hello-window/resources --locale en-GB
```

A valid bundle produces a summary on standard output. An invalid bundle returns
a non-zero exit code. Diagnostics name the relative resource and give one-based
line and column numbers. Try `en-XA` or `ar-XB` to select a generated locale.

## Open the hello window

Run the sample from the repository root on a desktop.

```sh
cargo run -p cabochon-hello-window -- run
```

The default shell opens a native window. Use F10 to open the first menu, arrow
keys to navigate, Enter to activate and Escape to dismiss. Tab moves between
controls. Select the greeting field in the inspector to type a new greeting.
Ctrl+Q quits. The application reports a display error when the desktop is
unavailable. Use `--shell headless` for automated sessions.

## Run the hello window without a display

Run a complete keyboard, menu and input-method script from the repository root.

```sh
cargo run -p cabochon-hello-window -- run --shell headless --fonts bundled \
  --script crates/cabochon-hello-window/tests/fixtures/hello.script
```

The transcript includes the localized title, menu labels, accessibility node
count, dispatched commands and remaining window count. Select `--locale en-XA`
to lengthen labels or `--locale ar-XB` for a mirrored layout. To try a
different title, copy `crates/cabochon-hello-window/resources`, edit
`locales/en-GB/hello.ftl` and pass the copy's path with `--resources`.

Use an empty directory for the document bundle.

```sh
out=$(mktemp -d)
cargo run -p cabochon-hello-window -- export --out "$out" --fonts bundled
ls "$out"
```

Compare `content.png`, `thumbnail.png`, `content.pdf` and `content-print.pdf`.
The bundle includes `accessibility.json`, `hit-map.json`, clipboard formats and
`export.json` with the fonts and fallbacks used. The system clipboard and print
queue remain unchanged. On Linux, **`--force` replaces the entire output
directory, including unrelated files**. The parent directory must exist. The
application refuses to replace its working directory or an ancestor.

In the application, File → Export uses `run --export-dir DIRECTORY`. Without
that argument an alert explains how to select a directory. Print prepares a
print-ready page. The appearance and zoom panels report the sample's fixed
palette and scale.
