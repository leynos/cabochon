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

/// Native handles must remain in the display and event adapters.
pub(super) fn desktop(module: &str, external: &str) -> bool {
    match external {
        "winit" => module == "present" || module.starts_with("event_loop/"),
        "softbuffer" => module == "present",
        "accesskit" | "accesskit_winit" => module.starts_with("event_loop/accessibility/"),
        _ => true,
    }
}

#[rstest::rstest]
#[case("winit", "lib")]
#[case("accesskit", "event_loop/input")]
#[case("softbuffer", "event_loop/mod")]
fn reject_desktop_leaks(#[case] name: &str, #[case] module: &str) {
    let aliases = super::Aliases::from([("dep".into(), name.into())]);
    let findings = super::evaluate(
        "cabochon-clerestory-hosted",
        module,
        &aliases,
        "use dep::Thing;",
    )
    .expect("valid probe");
    assert!(!findings.is_empty(), "accepted {name} inside {module}");
}
