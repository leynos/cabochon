//! Compile the dependencies of every build that a test starts.
//!
//! Run this through `make warm-test-builds` before the timed suite.

use std::io::Write as _;

#[path = "../tests/support/nested_builds.rs"]
mod nested_builds;

fn main() -> Result<(), nested_builds::Error> {
    let mut builds = vec![nested_builds::leaking_probe()?];
    for package in nested_builds::MEMBERS {
        builds.push(nested_builds::member(package)?);
    }
    let mut output = std::io::stdout().lock();
    for build in builds {
        let (items, compiled) = (build.api.items().count(), build.compiled.len());
        writeln!(
            output,
            "{items} public items, {compiled} dependencies compiled"
        )?;
    }
    warm_token_checks()?;
    writeln!(output, "token checks are warm")?;
    Ok(())
}

/// Compile the dependencies of the Enfilade token checks. The test that needs
/// them owns their settings, so this runs its warm-up entry point.
fn warm_token_checks() -> Result<(), nested_builds::Error> {
    let output = std::process::Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["test", "--locked", "--offline", "--package"])
        .args(["cabochon-enfilade", "--test", "compile", "--"])
        .args(["--exact", "warm_token_cases", "--ignored", "--nocapture"])
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    let report = String::from_utf8_lossy(&output.stderr);
    Err(format!("cannot warm the token checks: {report}").into())
}
