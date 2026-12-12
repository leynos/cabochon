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
  crates/cabochon-escutcheon/tests/fixtures/hello-window --locale en-GB
```

A valid bundle produces a summary on standard output. An invalid bundle returns
a non-zero exit code. Diagnostics name the relative resource and give one-based
line and column numbers. Try `en-XA` or `ar-XB` to select a generated locale.
