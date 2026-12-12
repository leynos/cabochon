//! Exercise the proof recipes with a local recorder and no network access.

use std::process::Command;

use rstest::rstest;

/// A recording adapter captures argument ordering, for example version checks
/// must run before Kani executes a proof.
fn recorded(target: &str) -> String {
    let result = Command::new("make")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "--silent",
            "--no-print-directory",
            target,
            "PROVER_TOOLS_CONTRACT_TEST=1",
            "PROVER_TOOLS=sh tests/fixtures/prover-probe.sh",
            "KANI_INSTALLATION=/probe/kani",
        ])
        .output()
        .expect("launch proof recipe");
    assert!(
        result.status.success(),
        "{target} failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).expect("recorder emits ASCII")
}

#[rstest]
#[case(
    "install-kani",
    "z3 install --repo-root . --install-dir .verus/z3\nkani install --repo-root .\n"
)]
#[case(
    "install-verus",
    "verus install --repo-root .\nz3 install --repo-root . --install-dir .verus/z3\n"
)]
#[case("kani", concat!("kani check-version --repo-root .\n", "kani exec --installation /probe/kani ",
    "--cwd crates/cabochon-lapidary --extra-arg=--package=cabochon-lapidary\n"))]
#[case(
    "verus",
    "verus run --repo-root . --proof-file verus/lapidary_proofs.rs\n"
)]
fn delegates_to_pinned_tool(#[case] target: &str, #[case] expected: &str) {
    assert_eq!(recorded(target), expected, "unexpected calls in {target}");
}

#[test]
fn pins_match_the_archive_and_tool_contract() {
    let revision = include_str!("../tools/rust-prover-tools/REF")
        .trim()
        .strip_prefix("ref: ")
        .expect("missing prover revision");
    assert!(
        revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()),
        "expected a full Git revision"
    );
    let version = include_str!("../tools/verus/VERSION").trim();
    let (digest, archive) = include_str!("../tools/verus/SHA256SUMS")
        .trim()
        .split_once("  ")
        .expect("missing Verus checksum");
    assert!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "expected a SHA-256 checksum"
    );
    assert_eq!(
        archive,
        format!("verus-{version}-x86-linux.zip"),
        "Verus release mismatch"
    );
    assert_eq!(
        include_str!("../tools/kani/VERSION").trim(),
        "0.67.0",
        "review Kani compatibility on upgrades"
    );
}
