# User Guide

This guide explains how to use the generated Cabochon project after rendering
it from the template.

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

## Reopen a live currency document

Use an empty, existing directory for each exercise. Build the host with
`cargo build -p cabochon-desk`. On Linux, start a window with
`target/debug/cabochon-desk --project DIR`, substituting the directory for
`DIR`. Choose **Create amount** (Ctrl+N) and **Insert** (Ctrl+E). The document
shows EUR 15.00 for the GBP 12.50 source. Open **Object** (Ctrl+I), change
**Hundredths** to `1500` and choose **Save amount** (Ctrl+S). The document now
shows EUR 18.00. Set **View** to `sterling` and choose **Apply view** (Ctrl+G)
to see GBP 15.00. Quit with Ctrl+Q and reopen the same directory. The two
values are views of one balance. The example uses a fixed rate of six fifths
and refuses fractions of a minor unit.

For a second exercise in a fresh directory, run these commands from the
repository root.

```sh
project=$(mktemp -d)
desk=target/debug/cabochon-desk
"$desk" --project "$project" create
"$desk" --project "$project" insert
"$desk" --project "$project" --binding rust save --minor 1500
"$desk" --project "$project" inspect
"$desk" --project "$project" inspect --emit print > currency.pdf
```

Use `--hosted` for window delivery of a single command. Direct inspection also
accepts `--emit pdf`, `raster`, `thumbnail`, `clipboard`, `accessibility` or
`hits`. Clipboard output describes the page geometry. Save accepts `--expected`
with the 32 hexadecimal digits from the inspector revision. After a conflict
inspect again before editing. Use `--read-only` to withhold write access, or
`--binding offline` to check provider absence. To recover, reopen with the
matching provider. A damaged object requires restoration from a known good
project copy. Close one host before opening another.

To change the compact definition, copy
`crates/cabochon-currency/currency.selectors` into the project and supply
`--declaration currency.selectors` on each invocation. Use a separate project
when changing the provider or selector contract. The host supports one exercise
balance and one placement per project.

## Work with linked notes

Build with `cargo build -p cabochon-workspace`. Run one command per process
with a project directory and a JSON request on standard input. A project
directory must already exist. The examples use a shell and `jq`.

```sh
project=$(mktemp -d)
workspace=target/debug/cabochon-workspace
note=$(echo '{"op":"create","folder":"Research","title":"Costs","text":"Initial"}' | "$workspace" "$project")
echo '{"op":"tree"}' | "$workspace" "$project"
echo "$note" | jq '{op:"edit",id,expected:.revision,change:{kind:"text",text:"Revised"}}' | "$workspace" "$project"
echo "$note" | jq '{op:"show",id}' | "$workspace" "$project" read-only
"$workspace" "$project" export > project.log
other=$(mktemp -d)
"$workspace" "$other" import < project.log
```

Keep the latest response for each edit. If another editor has published since
the previous response, reload with `show` before retrying. A note contains at
most 65,536 bytes of text, 256 outgoing note links and 32 placements. The
project tree lists at most 256 notes. Folders are virtual. Use a slash between
components and an empty string for the root.

The following examples replace the `change` object. Substitute the actual
identifiers from the relevant note, source or placement.

| Intent         | Change                                                             |
| -------------- | ------------------------------------------------------------------ |
| Move or rename | `{"kind":"locate","folder":"Archive","title":"Costs"}`             |
| Link           | `{"kind":"link","target":"NOTE_ID"}`                               |
| Unlink         | `{"kind":"unlink","target":"NOTE_ID"}`                             |
| Insert         | `{"kind":"insert","source":"SOURCE_ID","view":"full","width":320}` |
| Reorder        | `{"kind":"move","placement":"PLACEMENT_ID","index":0}`             |
| Change view    | `{"kind":"view","placement":"PLACEMENT_ID","view":"summary"}`      |
| Remove         | `{"kind":"remove","placement":"PLACEMENT_ID"}`                     |
| Undo           | `{"kind":"undo"}`                                                  |

Use widths of 32 to 640 logical pixels. Omit `pin` to follow the latest
committed revision or supply a revision identifier in `pin` at insertion. If
the source changes, a pinned view reports `stale`. A missing source or disabled
provider reports `unavailable`. An unknown provider reports `opaque`. A damaged
source reports `malformed`. Reopen after restoring the provider or source.
These states leave the placement intact.

### Edit an independent object

Use `focus` with a provider name and an initial value to create the source. To
reopen, replace `initial` with the returned `id`. To change it, include
`expected` with its current revision and `change` with one operation. Use
`{"kind":"undo"}` to undo an edit. Insert its identity in a note using `full` or
`summary`. The full view of a note shows its text, and its summary shows the
first 80 Unicode scalar values.

```json
{
  "op": "focus",
  "editor": "cabochon.frame",
  "initial": {
    "columns": [{"name": "Cost", "kind": "integer"}],
    "rows": [[5], [8]]
  }
}
```

A frame supports up to 128 rows and 16 named columns of `integer`, `boolean` or
`text` (up to 128 bytes). Select a cell with `{"kind":"select","cell":[1,0]}`
and set it with `{"kind":"set","value":9}`. Indices start at zero. Append a row
with `{"kind":"row","values":[12]}` or a column with
`{"kind":"column","column":{"name":"Paid","kind":"boolean"},"fill":false}`.

For `cabochon.diagram`, use a string for the initial source or change. This
editor accepts at most 8 KiB and 65 lines. Start with `flowchart LR` or
`flowchart TD`, then one directed edge per line. Use simple identifiers and
optional integer labels as shown below. Other Mermaid constructs remain
editable as source with a line and column diagnostic.

```mermaid
flowchart LR
    A[5] --> B[8]
```

For `cabochon.paint`, use rows of red, green, blue and alpha bytes such as
`[[[255,0,0,255]]]` for an opaque red pixel. Set a pixel with
`{"x":0,"y":0,"rgba":[0,255,0,255]}`. The origin is the top left. Each
dimension is between 1 and 64 pixels.

### Present a workspace page

Supply a note `show` request or a focused read to the `pdf` or `accessibility`
mode. Both modes withhold write authority. To open a window, wrap the read
request in a `read` field and use `desktop`. These commands continue the linked
note example.

```sh
read_note=$(echo "$note" | jq '{op:"show",id}')
echo "$read_note" | "$workspace" "$project" pdf > report.pdf
echo "$read_note" | "$workspace" "$project" accessibility
echo "$read_note" | jq '{read:.}' | "$workspace" "$project" desktop
```

Choose **Edit** (Ctrl+I) to show the inspector. For a note or diagram, enter
the text using JSON escapes without surrounding quotes. Use `\n` for a new line
and `\\` for a literal backslash. For a dataframe or bitmap, enter the JSON
change object. Choose **Save** (Ctrl+S), **Undo** (Ctrl+Z) or **Quit**
(Ctrl+Q). A failed command appears in the status band. If presentation fails
after a save, reopen the project to check its current revision.

The page contains heading and body text, column headings and values, directed
edges in reading order, bitmap placements and explicit status labels. The
preview supports a single 720 by 960 logical pixel page. Shorten content that
exceeds the page height before exporting. Use the direct command for large
drafts. A focused read returns the full source even when it does not fit the
preview.

### Measure continuity on a disposable project

The optional `evaluate` command applies real requests, including edits, and
returns counts only. For example, on an empty project this request checks that
the tree is empty.

```sh
echo '[{"request":{"op":"tree"},"check":{"pointer":"","equals":[]}}]' | "$workspace" "$other" evaluate
```

Results depend on the selected directory. The example reports a missed task if
the tree already contains notes. See
[knowledge workflows](knowledge-workflows.md) for the four-task exercise.

### Calculate from a selection

Use a disposable directory, the built workspace binary and `jq`. The host
supplies the accepted object keys as separate command arguments. Only grant
access to the intended sources. A project file cannot grant itself access.

```sh
workspace=target/debug/cabochon-workspace
project=$(mktemp -d)
note=$(echo '{"op":"create","folder":"","title":"Estimate","text":"units=12"}' | "$workspace" "$project")
key=$(echo "$note" | jq -r '.id')
selection=$(jq -n --arg id "$key" '{id:$id,address:{kind:"entity",name:"units"}}')
echo "$selection" | jq '{op:"tools",host:"notes",selection:.}' | "$workspace" "$project" formula "$key"
definition=$(echo "$selection" | jq '{expression:"a * 2",sources:[.]}')
result=$(echo "$definition" | jq '{op:"create",formula:.}' | "$workspace" "$project" formula "$key")
echo "$result"
status=$(echo "$result" | jq '{op:"status",id}')
echo "$status" | "$workspace" "$project" formula
echo "$status" | "$workspace" "$project" formula "$key"
```

The tool query offers Formula. Creation returns 24. Reopening without
permission reports `denied` and hides the number. Restoring permission shows 24
again. On a desktop, open an editable expression on the same selection.

```sh
echo "$definition" | jq '{host:"notes",formula:.}' | "$workspace" "$project" formula-desktop "$key"
```

Check the selector, grant and provisional result. Tab to the expression and
change the multiplier. Press Ctrl+S to calculate and save one new relationship,
using Insert live value, then Ctrl+Q to close. Closing without applying returns
`cancelled`. An unavailable tool returns an empty list. The expression may copy
`a`, scale it by a non-negative integer, or combine two sources with `a + b` or
`a - b`. Use integers or sterling hundredths throughout. Mixing units,
exceeding 64 bytes or overflowing signed 64-bit arithmetic fails.

After moving or editing a note, repeat the status query. A stale scalar can
show a verified `last_success` separately from a current value. No historical
currency value is shown. A missing provider or invalid expression reports
`broken`. Retry after recovery. To refresh the original relationship, supply
its current revision and authorize the result key as well as each source.

```sh
output=$(echo "$result" | jq -r '.id')
echo "$result" | jq '{op:"refresh",id,expected:.revision}' | "$workspace" "$project" formula "$key" "$output"
```

Keep the new revision for the next refresh. Refresh is explicit. The successful
response records the transition from refreshing to current. These permissions
govern tool calls in the trusted host. Anyone with direct access to the project
or an exported copy can read stored content.
