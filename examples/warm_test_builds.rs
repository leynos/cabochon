//! Compile the dependencies of every build that a test starts.
//!
//! Run this through `make warm-test-builds` before the timed suite.

use std::io::Write as _;

#[path = "../tests/support/nested_builds.rs"]
mod nested_builds;

fn main() -> Result<(), nested_builds::Error> {
    let builds = [nested_builds::lapidary()?, nested_builds::leaking_probe()?];
    let mut output = std::io::stdout().lock();
    for build in builds {
        let (items, compiled) = (build.api.items().count(), build.compiled.len());
        writeln!(
            output,
            "{items} public items, {compiled} dependencies compiled"
        )?;
    }
    Ok(())
}
