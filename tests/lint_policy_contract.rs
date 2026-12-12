//! Require inherited lints and exercise them with a clean and a failing crate.

#[path = "architecture/rules.rs"]
mod rules;

use std::process::{Command, Output};

use cap_std::{ambient_authority, fs_utf8::Dir};
use toml::Value;

/// Errors from Cargo, the disposable directory or manifest parsing.
type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn every_package_inherits_the_workspace_policy() -> TestResult<()> {
    let metadata = rules::workspace()?;
    let checkout = Dir::open_ambient_dir(&metadata.workspace_root, ambient_authority())?;
    let expected: Value = toml::from_str("workspace = true")?;
    for member in metadata.workspace_packages() {
        let path = member
            .manifest_path
            .strip_prefix(&metadata.workspace_root)?;
        let manifest: Value = toml::from_str(&checkout.read_to_string(path)?)?;
        if manifest.get("lints") != Some(&expected) {
            return Err(format!("{path} must inherit workspace lints").into());
        }
    }
    Ok(())
}

/// Materialize only the shared lint policy in a standalone probe package.
/// The empty workspace keeps Cargo from discovering a parent package.
fn probe_manifest() -> TestResult<String> {
    let root: Value = toml::from_str(include_str!("../Cargo.toml"))?;
    let lints = root
        .get("workspace")
        .and_then(|w| w.get("lints"))
        .ok_or("missing workspace lints")?;
    let mut manifest: toml::Table = toml::from_str(
        r#"
        [package]
        name = "cabochon-lint-probe"
        version = "0.0.0"
        edition = "2024"

        [workspace]
        "#,
    )?;
    manifest.insert("lints".to_owned(), lints.clone());
    Ok(toml::to_string(&manifest)?)
}

/// Compile a fixed local probe without downloading dependencies or inheriting
/// the outer test build's linker flags.
fn clippy_probe(source: &str) -> TestResult<Output> {
    let scratch = tempfile::tempdir()?;
    let path = camino::Utf8Path::from_path(scratch.path()).ok_or("non-UTF-8 probe directory")?;
    let dir = Dir::open_ambient_dir(path, ambient_authority())?;
    dir.create_dir("src")?;
    dir.write("src/lib.rs", source)?;
    dir.write("Cargo.toml", probe_manifest()?)?;
    dir.write("clippy.toml", include_bytes!("../clippy.toml"))?;
    dir.write(
        "rust-toolchain.toml",
        include_bytes!("../rust-toolchain.toml"),
    )?;
    Ok(Command::new("cargo")
        .args(["clippy", "--offline", "--message-format=json"])
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("CARGO_PROFILE_DEV_CODEGEN_BACKEND")
        .env_remove("CARGO_PROFILE_TEST_CODEGEN_BACKEND")
        .env_remove("CARGO_PROFILE_RELEASE_CODEGEN_BACKEND")
        .current_dir(path)
        .output()?)
}

#[test]
fn inherited_policy_rejects_each_violation() {
    let clean = clippy_probe(include_str!("fixtures/lint-probe/valid.rs.txt"))
        .expect("compile lint fixture");
    assert!(
        clean.status.success(),
        "clean probe failed: {}",
        String::from_utf8_lossy(&clean.stderr)
    );
    let invalid = clippy_probe(include_str!("fixtures/lint-probe/invalid.rs.txt"))
        .expect("compile lint fixture");
    assert!(
        !invalid.status.success(),
        "Clippy accepted the negative control"
    );
    let messages = String::from_utf8(invalid.stdout).expect("Cargo JSON is UTF-8");
    for lint in [
        "clippy::float_arithmetic",
        "clippy::cast_possible_truncation",
        "clippy::disallowed_methods",
        "unsafe_code",
    ] {
        assert!(
            messages.contains(&format!(r#""code":"{lint}""#)),
            "missing {lint} in {messages}"
        );
    }
}
