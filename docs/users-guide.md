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
