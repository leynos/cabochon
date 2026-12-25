# Verus release

The version and SHA-256 digest identify the Linux x86-64 archive on the
[upstream release](https://github.com/verus-lang/verus/releases/tag/release/0.2026.12.06.d8ac11a).
Update both files together from the same weekly release. In the same change,
set the exact `vstd` version in the workspace `Cargo.toml` to the build
published with that release, and refresh `Cargo.lock`. The contract test
compares only the dates, so check the build suffix by hand if a day has more
than one. Run `make install-verus` to verify the download and install the
matching solver, then `make verus` to check the proof entry point.
