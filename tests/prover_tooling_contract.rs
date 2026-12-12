//! Exercise the proof recipes with a local recorder and no network access.

use std::process::Command;

use rstest::rstest;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Recipe {
    InstallKani,
    Kani,
    InstallVerus,
    Verus,
}

impl Recipe {
    const fn target(self) -> &'static str {
        match self {
            Self::InstallKani => "install-kani",
            Self::Kani => "kani",
            Self::InstallVerus => "install-verus",
            Self::Verus => "verus",
        }
    }

    const fn calls(self) -> &'static str {
        match self {
            Self::InstallKani => concat!(
                "z3 install --repo-root . --install-dir .verus/z3\n",
                "kani install --repo-root .\n"
            ),
            Self::Kani => concat!(
                "kani check-version --repo-root .\n",
                "kani exec --installation /probe/kani --cwd crates/cabochon-lapidary ",
                "--extra-arg=--package=cabochon-lapidary\n"
            ),
            Self::InstallVerus => concat!(
                "verus install --repo-root .\n",
                "z3 install --repo-root . --install-dir .verus/z3\n"
            ),
            Self::Verus => "verus run --repo-root . --proof-file verus/lapidary_proofs.rs\n",
        }
    }
}

#[derive(Clone, Copy)]
enum ProbeMode {
    Record,
    DryRun,
}

/// Run one prover target through the recorder or a non-executing dry run.
fn make_recipe_output(recipe: Recipe, mode: ProbeMode) -> String {
    let target = recipe.target();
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
fn expected_expansion(recipe: Recipe) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    expected_source_lines(recipe)
        .into_iter()
        .map(|command| {
            command
                .replace("$(PROVER_TOOLS)", "PROVER_TOOLS_SENTINEL")
                .replace("$(CURDIR)", root)
                .replace("$$PATH", "$PATH")
                .replace("$(KANI_INSTALLATION)", "/probe/kani")
                .replace("$(VERUS_PROOF_FILE)", "verus/lapidary_proofs.rs")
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
    let source_kani_prefix = concat!(
        "CABOCHON_KANI_Z3=\"$(CURDIR)/.verus/z3/z3\" ",
        "PATH=\"$(CURDIR)/tools/kani:$$PATH\""
    );
    let approved_source_prefix = "PATH=\"$(CURDIR)/.verus/z3:$$PATH\"";
    commands
        .replace("\\\n", " ")
        .replace(&alternate_kani_prefix, &approved_kani_prefix)
        .replace(source_kani_prefix, approved_source_prefix)
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}

/// Read the four simple target recipes, joining only Make line continuations.
fn source_recipe_lines(makefile: &str, recipe: Recipe) -> Option<Vec<String>> {
    let header = format!("\n{}:", recipe.target());
    if makefile.matches(&header).count() != 1 {
        return None;
    }
    let (_, body) = makefile.split_once(&header)?;
    let header_tail = body.lines().next()?;
    let header_settings = header_tail
        .split_once("##")
        .map_or(header_tail, |(before, _)| before);
    if !header_settings.trim().is_empty() {
        return None;
    }
    let mut recipes = String::new();
    for line in body.lines().skip(1) {
        if line.starts_with('\t') {
            recipes.push_str(line);
            recipes.push('\n');
        } else if !line.trim().is_empty() && !line.trim_start().starts_with('#') {
            break;
        }
    }
    Some(command_lines(&recipes))
}

/// Construct the only accepted source recipe from the recorder's tool calls.
fn expected_source_lines(recipe: Recipe) -> Vec<String> {
    recipe
        .calls()
        .lines()
        .map(|call| {
            if recipe == Recipe::Kani && call.starts_with("kani exec ") {
                format!(
                    "PATH=\"$(CURDIR)/.verus/z3:$$PATH\" $(PROVER_TOOLS) {}",
                    call.replace(
                        "--installation /probe/kani",
                        "--installation \"$(KANI_INSTALLATION)\""
                    )
                )
            } else if recipe == Recipe::Verus {
                format!(
                    "VERUS_Z3_PATH=\"$(CURDIR)/.verus/z3/z3\" $(PROVER_TOOLS) {}",
                    call.replace(
                        "--proof-file verus/lapidary_proofs.rs",
                        "--proof-file \"$(VERUS_PROOF_FILE)\""
                    )
                )
            } else {
                format!("$(PROVER_TOOLS) {call}")
            }
        })
        .collect()
}

/// Require every logical recipe line to match its approved delegating command.
fn source_recipes_match(makefile: &str, recipe: Recipe) -> bool {
    source_recipe_lines(makefile, recipe)
        .is_some_and(|actual| actual == command_lines(&expected_source_lines(recipe).join("\n")))
}

#[rstest]
#[case(Recipe::InstallKani)]
#[case(Recipe::InstallVerus)]
#[case(Recipe::Kani)]
#[case(Recipe::Verus)]
fn delegates_to_pinned_tool(#[case] recipe: Recipe) {
    let target = recipe.target();
    assert!(
        source_recipes_match(include_str!("../Makefile"), recipe),
        "unapproved Makefile recipe in {target}"
    );
    let expanded_expected = expected_expansion(recipe);
    let actual = make_recipe_output(recipe, ProbeMode::DryRun);
    assert_eq!(
        command_lines(&actual),
        command_lines(&expanded_expected),
        "unexpected expanded commands in {target}. Expected {expanded_expected:?}, got {actual:?}"
    );
    assert_eq!(
        make_recipe_output(recipe, ProbeMode::Record),
        recipe.calls(),
        "unexpected calls in {target}"
    );
}

#[rstest]
#[case("$(shell curl --fail https://example.invalid/tool.zip)", false)]
#[case("curl --fail https://example.invalid/tool.zip", false)]
#[case("unzip tool.zip", false)]
#[case("sha256sum tool.zip", false)]
#[case("cargo kani run", false)]
#[case("$(PROVER_TOOLS) z3 install --repo-root .; echo extra", false)]
#[case("@echo hidden extra", true)]
fn source_preflight_rejects_unapproved_recipe_edits(
    #[case] bad_recipe: &str,
    #[case] append: bool,
) {
    let makefile = include_str!("../Makefile");
    let allowed = "$(PROVER_TOOLS) z3 install --repo-root . --install-dir .verus/z3";
    let replacement = if append {
        format!("{allowed}\n\t{bad_recipe}")
    } else {
        bad_recipe.to_owned()
    };
    let mutated = makefile.replacen(allowed, &replacement, 1);
    assert!(
        mutated != makefile,
        "negative-control mutation was not applied"
    );
    assert!(
        !source_recipes_match(&mutated, Recipe::InstallKani),
        "source preflight accepted {bad_recipe}"
    );
}

#[test]
fn source_preflight_rejects_header_commands() {
    let makefile = include_str!("../Makefile");
    let mutated = makefile.replacen(
        "install-kani: ## Install the pinned Kani release and its Z3 solver",
        "install-kani: ; curl --fail https://example.invalid/tool.zip ## Install Kani",
        1,
    );
    assert!(mutated != makefile, "header mutation was not applied");
    assert!(
        !source_recipes_match(&mutated, Recipe::InstallKani),
        "source preflight accepted an inline header command"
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
    let valid = expected_expansion(Recipe::Kani);
    let mutated = if append {
        format!("{valid}\n{bad}")
    } else {
        valid.replacen(
            "PROVER_TOOLS_SENTINEL kani check-version --repo-root .",
            bad,
            1,
        )
    };
    assert_ne!(
        command_lines(&mutated),
        command_lines(&valid),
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
