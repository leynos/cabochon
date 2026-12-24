//! Holds Cabochon's development backend and explicit non-development routes.
//!
//! These tests cover repository-specific Cargo and workflow wiring. They use
//! breaching fixtures so deleting an installer or an exclusion cannot pass over
//! an empty set. The compiler invocation itself is checked separately with a
//! verbose pinned-nightly build.

use rstest::rstest;
use serde_norway::Value;

#[path = "build_backend_contract/ci_installs.rs"]
mod ci_installs;
#[path = "build_backend_contract/pinned_linker.rs"]
mod pinned_linker;
#[path = "build_backend_contract/release.rs"]
mod release;
#[path = "build_backend_contract/suite_jobs.rs"]
mod suite_jobs;

const CONFIG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/.cargo/config.toml"));
const CI: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/ci.yml"
));
const PUBLISHER: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/coverage-main.yml"
));
const RELEASE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/release.yml"
));

const SETUP_RUST: &str = "leynos/shared-actions/.github/actions/setup-rust@LIVE";
const INSTALL_WHITAKER: &str = "leynos/shared-actions/.github/actions/install-whitaker@LIVE";
const INSTALL_MDTABLEFIX: &str = "leynos/shared-actions/.github/actions/install-mdtablefix@LIVE";
const MARKDOWNLINT_ACTION: &str = "DavidAnson/markdownlint-cli2-action@LIVE";
const SETUP_UV: &str = "astral-sh/setup-uv@LIVE";

/// Returns a YAML job's steps, rejecting absent or empty lists.
fn steps<'a>(workflow: &'a Value, job: &str) -> Result<&'a [Value], String> {
    workflow
        .get("jobs")
        .and_then(|jobs| jobs.get(job))
        .and_then(|job_value| job_value.get("steps"))
        .and_then(Value::as_sequence)
        .filter(|steps| !steps.is_empty())
        .map(Vec::as_slice)
        .ok_or_else(|| format!("{job} has no readable steps"))
}

/// Stands for the revision Dependabot currently pins in the live workflow.
const LIVE: &str = "LIVE";

/// A commit SHA for synthetic fixture workflows.
const FIXTURE_SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// Replaces each `<action path>@LIVE` with the revision the live CI workflow
/// pins for that action, so a mutation never restates a Dependabot-managed SHA.
fn expand_live(text: &str) -> String {
    let mut expanded = text.to_owned();
    while let Some(at) = expanded.find(&format!("@{LIVE}")) {
        let start = expanded
            .get(..at)
            .and_then(|head| {
                head.rfind(|character: char| {
                    !(character.is_ascii_alphanumeric() || "_./-".contains(character))
                })
                .map(|index| index + 1)
            })
            .unwrap_or(0);
        let path = expanded.get(start..at).unwrap_or_default().to_owned();
        let marker = format!("{path}@");
        let Some(revision) = CI
            .match_indices(&marker)
            .filter_map(|(index, _)| CI.get(index + marker.len()..index + marker.len() + 40))
            .find(|candidate| is_full_sha(candidate))
        else {
            panic!("the live CI workflow must pin {path} to a full SHA");
        };
        expanded.replace_range(at..at + 1 + LIVE.len(), &format!("@{revision}"));
    }
    expanded
}

/// Splits an action reference into its path and revision.
fn split_action(reference: &str) -> (&str, &str) {
    reference.split_once('@').unwrap_or((reference, ""))
}

/// Whether the revision is a full commit SHA, the only immutable form.
fn is_full_sha(revision: &str) -> bool {
    revision.len() == 40 && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Returns the first step using the action at its path, pinned to a full commit
/// SHA. The SHA itself belongs to Dependabot, so it is not restated here.
fn action_step<'a>(steps: &'a [Value], action: &str) -> Option<(usize, &'a Value)> {
    let (path, _) = split_action(action);
    steps.iter().enumerate().find(|(_, step)| {
        step.get("uses")
            .and_then(Value::as_str)
            .map(split_action)
            .is_some_and(|(uses_path, revision)| uses_path == path && is_full_sha(revision))
    })
}

/// Returns the first named step.
fn named_step<'a>(steps: &'a [Value], name: &str) -> Option<(usize, &'a Value)> {
    steps
        .iter()
        .enumerate()
        .find(|(_, step)| step.get("name").and_then(Value::as_str) == Some(name))
}

/// Returns one environment or action-input value as a string.
fn field<'a>(step: &'a Value, table: &str, key: &str) -> Option<&'a str> {
    step.get(table)?.get(key)?.as_str()
}

/// Checks that a step cannot be skipped or softened.
fn is_binding(step: &Value) -> bool {
    step.get("if").is_none() && step.get("continue-on-error").is_none()
}

/// Checks that a coverage action selects LLVM and excludes development flags.
fn coverage_route(step: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    for key in ["DEV", "TEST"] {
        let env_key = format!("CARGO_PROFILE_{key}_CODEGEN_BACKEND");
        if field(step, "env", &env_key) != Some("llvm") {
            problems.push(format!("{env_key} must select llvm"));
        }
    }
    let flags = field(step, "env", "RUSTFLAGS").unwrap_or_default();
    let has_development_flag = ["-Zthreads", "-fuse-ld=mold", "cranelift"]
        .into_iter()
        .any(|flag| flags.contains(flag));
    if !flags.contains("-fuse-ld=lld") || has_development_flag {
        problems.push("coverage RUSTFLAGS must select lld without development flags".to_owned());
    }
    if field(step, "env", "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER") != Some("clang") {
        problems.push("coverage must drive lld through clang".to_owned());
    }
    problems
}

/// Checks that the warm-up shares the settings in Cargo's fingerprint with the
/// coverage step. A difference would compile the nested builds inside a test.
fn warm_up_problems(steps: &[Value], coverage: &Value) -> Vec<String> {
    let Some((_, warm)) = named_step(steps, "Warm the builds that tests start") else {
        return vec!["coverage must follow a warm-up step".to_owned()];
    };
    [
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER",
        "CARGO_PROFILE_DEV_CODEGEN_BACKEND",
        "CARGO_PROFILE_TEST_CODEGEN_BACKEND",
    ]
    .into_iter()
    .filter(|key| field(warm, "env", key) != field(coverage, "env", key))
    .map(|key| format!("the warm-up and coverage must agree on {key}"))
    .collect()
}

/// Reports gaps in one coverage workflow's suite job.
fn coverage_problems(text: &str, job: &str) -> Result<Vec<String>, String> {
    let workflow: Value = serde_norway::from_str(text).map_err(|error| error.to_string())?;
    let steps = steps(&workflow, job)?;
    let coverage = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| {
            step.get("uses")
                .and_then(Value::as_str)
                .is_some_and(|uses| uses.contains("/generate-coverage@"))
        })
        .collect::<Vec<_>>();
    if coverage.len() != 1 {
        return Err(format!("{job} must run exactly one coverage action"));
    }
    let Some(&(coverage_at, action)) = coverage.first() else {
        return Err(format!("{job} has no coverage action"));
    };
    let mut problems = coverage_route(action);
    problems.extend(warm_up_problems(steps, action));
    let isolation = named_step(steps, "Check coverage flag isolation");
    if !isolation.is_some_and(|(at, step)| {
        at < coverage_at
            && is_binding(step)
            && step.get("run").and_then(Value::as_str).is_some_and(|run| {
                run.contains("[[ -v CARGO_ENCODED_RUSTFLAGS ]]") && run.contains("exit 1")
            })
    }) {
        problems.push("coverage must reject inherited encoded Rust flags before use".to_owned());
    }
    Ok(problems)
}

/// Scenario: the two live coverage lanes use the same excluded backend.
#[rstest]
#[case::pull_request(CI, "build-test")]
#[case::publisher(PUBLISHER, "coverage-upload")]
fn coverage_uses_llvm_in_both_lanes(#[case] workflow: &str, #[case] job: &str) {
    let found = coverage_problems(workflow, job).expect("read coverage workflow");
    assert!(found.is_empty(), "{job}: {found:?}");
}

/// Scenario: a coverage lane drops one exclusion or inherits a dev flag.
///
/// Invariant: each mutation is detected at the actual action step.
#[rstest]
#[case::missing_dev("CARGO_PROFILE_DEV_CODEGEN_BACKEND: llvm", "")]
#[case::missing_test("CARGO_PROFILE_TEST_CODEGEN_BACKEND: llvm", "")]
#[case::leaked_cranelift(
    "          RUSTFLAGS: -C link-arg=-fuse-ld=lld",
    "          RUSTFLAGS: -Zthreads=8 -Clink-arg=-fuse-ld=mold"
)]
#[case::encoded_guard_removed("[[ -v CARGO_ENCODED_RUSTFLAGS ]]", "[[ false ]]")]
fn coverage_mutations_are_detected(#[case] old: &str, #[case] new: &str) {
    let mutated = CI.replace(old, new);
    assert_ne!(mutated, CI, "fixture did not mutate the workflow");
    let problems = coverage_problems(&mutated, "build-test").expect("read mutated coverage");
    assert_ne!(
        problems,
        [] as [String; 0],
        "coverage mutation must be detected"
    );
}

/// Scenario: the publisher cannot silently fall back to development routing.
#[rstest]
#[case::llvm_removed("CARGO_PROFILE_DEV_CODEGEN_BACKEND: llvm", "")]
#[case::encoded_guard_removed("[[ -v CARGO_ENCODED_RUSTFLAGS ]]", "[[ false ]]")]
fn publisher_exclusion_mutations_are_detected(#[case] old: &str, #[case] new: &str) {
    let mutated = PUBLISHER.replace(old, new);
    assert_ne!(mutated, PUBLISHER, "fixture did not mutate the publisher");
    let problems =
        coverage_problems(&mutated, "coverage-upload").expect("read mutated publisher workflow");
    assert_ne!(
        problems,
        [] as [String; 0],
        "publisher mutation must be detected"
    );
}

/// Scenario: only the warm-up step, which comes first, loses a setting.
#[rstest]
#[case::linker("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER: clang")]
#[case::profile("CARGO_PROFILE_DEV_CODEGEN_BACKEND: llvm")]
fn warm_up_drift_is_detected(
    #[case] setting: &str,
    #[values((CI, "build-test"), (PUBLISHER, "coverage-upload"))] lane: (&str, &str),
) {
    let (workflow, job) = lane;
    let mutated = workflow.replacen(setting, "", 1);
    assert_ne!(mutated, workflow, "fixture did not mutate {job}");
    let problems = coverage_problems(&mutated, job).expect("read mutated warm-up");
    assert!(
        matches!(problems.as_slice(), [only] if only.contains("warm-up")),
        "{job} must report only the warm-up drift: {problems:?}"
    );
}

/// Checks the default backend in Cargo's parsed configuration.
fn default_backend_problems(config: &str) -> Result<Vec<String>, String> {
    let parsed: toml::Value = toml::from_str(config).map_err(|error| error.to_string())?;
    let mut problems = Vec::new();
    if parsed
        .get("unstable")
        .and_then(|table| table.get("codegen-backend"))
        .and_then(toml::Value::as_bool)
        != Some(true)
    {
        problems.push("unstable.codegen-backend must be enabled".to_owned());
    }
    for profile in ["dev", "test"] {
        let selected = parsed
            .get("profile")
            .and_then(|table| table.get(profile))
            .and_then(|table| table.get("codegen-backend"));
        if selected.is_some_and(|backend| backend.as_str() != Some("llvm")) {
            problems.push(format!(
                "profile.{profile} must leave the backend unset or select llvm"
            ));
        }
    }
    Ok(problems)
}

/// Scenario: Cargo auto-discovers this file for development commands.
///
/// Uncommenting the Cranelift selection is a persistent opt-in that needs this contract
/// updated.
#[test]
fn cargo_configuration_leaves_the_backend_on_llvm() {
    let found = default_backend_problems(CONFIG).expect("read Cargo configuration");
    assert!(found.is_empty(), "{found:?}");
}

/// Scenario: a Cranelift selection is added or the unstable key is removed.
#[rstest]
#[case::cranelift_selected(CONFIG.replace(
    "# codegen-backend = \"cranelift\"",
    "codegen-backend = \"cranelift\"",
))]
#[case::test_profile_selected(format!(
    "{CONFIG}\n[profile.test]\ncodegen-backend = \"cranelift\"\n"
))]
#[case::feature_removed(CONFIG.replace("codegen-backend = true", ""))]
fn a_cranelift_default_or_missing_gate_is_detected(#[case] config: String) {
    let problems = default_backend_problems(&config).expect("read mutated Cargo configuration");
    assert_ne!(problems, [] as [String; 0], "the mutation must be detected");
}

/// Scenario: a backend-looking string in another TOML key is not a setting.
#[test]
fn backend_text_in_an_environment_value_is_not_a_default() {
    let config = concat!(
        "[unstable]\ncodegen-backend = true\n",
        "[profile.dev]\nopt-level = 1\n",
        "[env]\nBACKEND_HINT = \"codegen-backend=cranelift\"\n"
    );
    let problems = default_backend_problems(config).expect("read backend value fixture");
    assert!(problems.is_empty(), "{problems:?}");
}

/// Scenario: a step's `uses` is matched against an action path.
///
/// Invariant: the path must match and the revision must be a full commit SHA,
/// whichever SHA Dependabot has pinned.
#[rstest]
#[case::current("astral-sh/setup-uv@0123456789abcdef0123456789abcdef01234567", true)]
#[case::other_valid_sha("astral-sh/setup-uv@fedcba9876543210fedcba9876543210fedcba98", true)]
#[case::other_path("astral-sh/other@0123456789abcdef0123456789abcdef01234567", false)]
#[case::missing_revision("astral-sh/setup-uv", false)]
#[case::tag("astral-sh/setup-uv@v5", false)]
#[case::short("astral-sh/setup-uv@0123456789abcdef", false)]
#[case::overlong("astral-sh/setup-uv@0123456789abcdef0123456789abcdef012345670", false)]
#[case::non_hex("astral-sh/setup-uv@0123456789abcdef0123456789abcdef0123456z", false)]
fn action_step_matches_path_and_full_sha(#[case] uses: &str, #[case] found: bool) {
    let steps: Vec<Value> =
        serde_norway::from_str(&format!("- uses: {uses}\n")).expect("parse the fixture step");
    assert_eq!(
        action_step(&steps, SETUP_UV).is_some(),
        found,
        "{uses} must{} match",
        if found { "" } else { " not" }
    );
}
