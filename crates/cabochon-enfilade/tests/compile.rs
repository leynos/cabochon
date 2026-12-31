//! Preserve semantic token boundaries at compile time.
//!
//! `trybuild` compiles this crate's dependencies and takes its flags and output
//! directory from the environment. Coverage changes both, so the cases run in a
//! child process with fixed settings. `make warm-test-builds` runs the same
//! child before the timed suite.

use std::{
    path::Path,
    process::{Command, Output},
};

#[path = "../../../tests/support/nested_settings.rs"]
mod nested_settings;

/// Preserve process, encoding and policy failures.
type Error = Box<dyn std::error::Error>;

/// Run `token_cases` under settings that do not vary with the caller.
fn run_token_cases() -> Result<Output, Error> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("missing workspace root")?;
    let target = root.join("target/nested/trybuild");
    let output = Command::new(std::env::current_exe()?)
        .args(["--exact", "token_cases", "--ignored", "--nocapture"])
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("CARGO_TARGET_DIR", &target)
        .env("CARGO_BUILD_BUILD_DIR", &target)
        .envs(nested_settings::FIXED)
        .output()?;
    if output.status.success() {
        return Ok(output);
    }
    Err(format!(
        "token checks failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
    .into())
}

/// Name compiled dependencies, leaving out this crate and its test cases.
fn cold_dependencies(report: &str) -> Vec<String> {
    let mut found = nested_settings::compiled(report);
    found.retain(|line| !line.contains(env!("CARGO_PKG_NAME")));
    found
}

#[test]
#[ignore = "started by identity_and_trait_bounds, which fixes its environment"]
fn token_cases() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/revision_is_not_object.rs");
    cases.compile_fail("tests/ui/plain_type_is_not_token.rs");
    cases.pass("tests/ui/semantic_tokens_compile.rs");
}

#[test]
#[ignore = "started by make warm-test-builds, which may compile dependencies"]
fn warm_token_cases() -> Result<(), Error> { run_token_cases().map(drop) }

#[test]
fn identity_and_trait_bounds() -> Result<(), Error> {
    let output = run_token_cases()?;
    let report = String::from_utf8(output.stderr)?;
    if !report.contains("tests/ui/revision_is_not_object.rs") {
        return Err(format!("the token cases did not run: {report}").into());
    }
    let cold = cold_dependencies(&report);
    if !cold.is_empty() {
        return Err(format!("run `make warm-test-builds` first; compiled {cold:?}").into());
    }
    Ok(())
}

#[test]
fn a_cold_build_names_its_dependency() {
    let report = "   Compiling nutype v0.8.0\n    Checking cabochon-enfilade v0.1.0\n";
    assert_eq!(
        cold_dependencies(report),
        ["Compiling nutype v0.8.0"],
        "report dependencies, not the crate under test"
    );
}
