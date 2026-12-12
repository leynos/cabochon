//! Exercise the proof recipes with a local recorder and no network access.

use std::process::Command;

use rstest::rstest;

#[derive(Clone, Copy)]
enum ProbeMode {
    Record,
    DryRun,
}

/// Run one prover target through the recorder or a non-executing dry run.
fn make_recipe_output(target: &str, mode: ProbeMode) -> String {
    let (flags, prover_tools) = match mode {
        ProbeMode::Record => (&["--silent"][..], "sh tests/fixtures/prover-probe.sh"),
        ProbeMode::DryRun => (&["--dry-run"][..], "PROVER_TOOLS_SENTINEL"),
    };
    let result = Command::new("make")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(flags)
        .args([
            "--no-print-directory",
            target,
            "PROVER_TOOLS_CONTRACT_TEST=1",
        ])
        .arg(format!("PROVER_TOOLS={prover_tools}"))
        .arg("KANI_INSTALLATION=/probe/kani")
        .output()
        .expect("launch proof recipe");
    assert!(
        result.status.success(),
        "make {flags:?} {target} failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).expect("recorder emits ASCII")
}

/// Add the environment assignments used by Kani and Verus recipes.
fn expected_expansion(target: &str, recorded_calls: &str) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    recorded_calls
        .lines()
        .map(|call| {
            if target == "kani" && call.starts_with("kani exec ") {
                format!(
                    "PATH=\"{root}/.verus/z3:$PATH\" PROVER_TOOLS_SENTINEL {}",
                    call.replace(
                        "--installation /probe/kani",
                        "--installation \"/probe/kani\""
                    )
                )
            } else if target == "verus" {
                format!(
                    "VERUS_Z3_PATH=\"{root}/.verus/z3/z3\" PROVER_TOOLS_SENTINEL {}",
                    call.replace(
                        "--proof-file verus/lapidary_proofs.rs",
                        "--proof-file \"verus/lapidary_proofs.rs\""
                    )
                )
            } else {
                format!("PROVER_TOOLS_SENTINEL {call}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Normalize recipe continuations and whitespace without losing arguments.
fn command_lines(commands: &str) -> Vec<String> {
    let root = env!("CARGO_MANIFEST_DIR");
    let alternate_kani_prefix =
        format!("CABOCHON_KANI_Z3=\"{root}/.verus/z3/z3\" PATH=\"{root}/tools/kani:$PATH\"");
    let approved_kani_prefix = format!("PATH=\"{root}/.verus/z3:$PATH\"");
    commands
        .replace("\\\n", " ")
        .replace(&alternate_kani_prefix, &approved_kani_prefix)
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}

/// Compare complete command sequences after normalizing Make continuations.
fn commands_match(actual: &str, expected: &str) -> bool {
    command_lines(actual) == command_lines(expected)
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
    let expanded_expected = expected_expansion(target, expected);
    let actual = make_recipe_output(target, ProbeMode::DryRun);
    assert!(
        commands_match(&actual, &expanded_expected),
        "unexpected expanded commands in {target}. Expected {expanded_expected:?}, got {actual:?}"
    );
    assert_eq!(
        make_recipe_output(target, ProbeMode::Record),
        expected,
        "unexpected calls in {target}"
    );
}

#[rstest]
#[case("curl --fail https://example.invalid/tool.zip", false)]
#[case("unzip tool.zip", false)]
#[case("sha256sum tool.zip", false)]
#[case("cargo kani run", false)]
#[case("untracked-helper --verify", true)]
#[case("@curl --fail https://example.invalid/tool.zip", true)]
#[case(
    "PROVER_TOOLS_SENTINEL kani check-version --repo-root .; echo extra",
    false
)]
fn rejects_direct_or_extra_commands(#[case] bad: &str, #[case] append: bool) {
    let valid = make_recipe_output("kani", ProbeMode::DryRun);
    let mutated = if append {
        format!("{valid}\n{bad}")
    } else {
        valid.replacen(
            "PROVER_TOOLS_SENTINEL kani check-version --repo-root .",
            bad,
            1,
        )
    };
    assert!(
        !commands_match(&mutated, &valid),
        "expanded command guard must reject {bad}"
    );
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
