//! Module ownership policies for application adapters.

/// Keep application arguments, subscriber and manifest at the boundary.
pub(super) fn sample_dependency(module: &str, external: &str) -> bool {
    match external {
        "clap" => module == "cli",
        "logos" | "chumsky" => module == "script/syntax",
        "tracing-subscriber" => module == "telemetry",
        "serde" | "serde_json" => module == "export/wire",
        "rustix" | "cap-tempfile" => module == "export/publish",
        _ => true,
    }
}

#[rstest::rstest]
#[case("clap")]
#[case("serde_json")]
#[case("tracing-subscriber")]
#[case("logos")]
#[case("rustix")]
fn reject_application_leaks(#[case] name: &str) {
    let aliases = super::Aliases::from([("dep".into(), name.into())]);
    let issues = super::evaluate("cabochon-hello-window", "app", &aliases, "use dep::Thing;")
        .expect("parse probe");
    assert!(
        !issues.is_empty(),
        "accepted {name} in the application model"
    );
}
