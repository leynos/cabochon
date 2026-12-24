//! Compile the dependencies of every build that a test starts.
//!
//! Run this through `make warm-test-builds` before the timed suite.

#[path = "../tests/support/nested_builds.rs"]
mod nested_builds;

fn main() -> Result<(), nested_builds::Error> {
    nested_builds::lapidary()?;
    nested_builds::leaking_probe()?;
    Ok(())
}
