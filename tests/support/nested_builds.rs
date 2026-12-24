//! Cargo builds that a test starts, shared with their warm-up program.
//!
//! `make warm-test-builds` runs these functions before the timed suite. Both
//! callers use one target directory, one environment and one set of flags, so
//! the test finds every dependency already compiled. Add a function here for
//! any new test that starts a build with dependencies, and call it from
//! `examples/warm_test_builds.rs`.

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};

/// Preserve filesystem, compiler and rustdoc decoding failures.
pub(crate) type Error = Box<dyn std::error::Error>;

/// Persistent output, separate from the suite's own build.
pub(crate) fn target() -> Utf8PathBuf {
    Utf8Path::new(env!("CARGO_MANIFEST_DIR")).join("target/nested/public-api")
}

/// Child builds must not inherit test coverage instrumentation.
fn public_api(manifest: &Utf8Path) -> Result<public_api::PublicApi, Error> {
    let json = rustdoc_json::Builder::default()
        .manifest_path(manifest)
        .target_dir(target())
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_ENCODED_RUSTFLAGS", "")
        .env("RUSTDOCFLAGS", "")
        .build()?;
    Ok(public_api::Builder::from_rustdoc_json(json).build()?)
}

/// Document the production crate.
pub(crate) fn lapidary() -> Result<public_api::PublicApi, Error> {
    let root = Utf8Path::new(env!("CARGO_MANIFEST_DIR"));
    public_api(&root.join("crates/cabochon-lapidary/Cargo.toml"))
}

/// Document a crate that deliberately exposes two adapter details.
pub(crate) fn leaking_probe() -> Result<public_api::PublicApi, Error> {
    let temp = tempfile::tempdir()?;
    let root = Utf8Path::from_path(temp.path()).ok_or("temporary path is not UTF-8")?;
    let dir = Dir::open_ambient_dir(root, ambient_authority())?;
    dir.write("Cargo.lock", include_bytes!("../../Cargo.lock"))?;
    dir.write(
        "Cargo.toml",
        r#"[package]
name="api-probe"
edition="2024"
version="0.0.0"
[dependencies]
serde="1.0.229"
serde_json="1.0.157"
[lib]
path="lib.rs"
[workspace]
"#,
    )?;
    dir.write(
        "lib.rs",
        r"//! Deliberately expose two adapter details.
pub type Leak=serde_json::Value;
pub fn leak()->serde::de::value::Error { todo!() }
",
    )?;
    public_api(&root.join("Cargo.toml"))
}
