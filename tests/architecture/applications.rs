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

/// Keep database handles and archive representations out of history policy.
pub(super) fn store(module: &str, external: &str) -> bool {
    match external {
        "redb" | "cap-std" => module == "database",
        "serde" | "serde_json" | "serde_path_to_error" | "base64" | "sha2" => module == "wire",
        "uuid" => matches!(module, "model" | "wire"),
        "bytebudget" => module == "model",
        "memchr" => module == "lib",
        _ => true,
    }
}

#[rstest::rstest]
#[case("redb", "wire")]
#[case("serde_json", "model")]
#[case("cap-std", "lib")]
fn reject_store_leaks(#[case] name: &str, #[case] module: &str) {
    let aliases = super::Aliases::from([("dep".into(), name.into())]);
    let findings = super::evaluate("cabochon-store", module, &aliases, "use dep::Thing;")
        .expect("valid probe");
    assert!(!findings.is_empty(), "accepted {name} inside {module}");
}

/// The grammar, payload codec and rendering contract have separate owners.
pub(super) fn currency(module: &str, external: &str) -> bool {
    match external {
        "chumsky" | "logos" => module == "syntax",
        "serde" | "serde_json" => module == "payload",
        "cabochon-lapidary" => module == "scene",
        "monotony" => module == "invocation",
        _ => true,
    }
}

#[rstest::rstest]
#[case("chumsky", "payload")]
#[case("serde", "scene")]
#[case("cabochon-lapidary", "lib")]
fn reject_currency_leaks(#[case] name: &str, #[case] module: &str) {
    let aliases = super::Aliases::from([("dep".into(), name.into())]);
    let findings = super::evaluate("cabochon-currency", module, &aliases, "use dep::Thing;")
        .expect("valid probe");
    assert!(!findings.is_empty(), "accepted {name} inside {module}");
}

/// Delegate each application or provider to its own adapter policy.
pub(super) fn permitted(package: &str, module: &str, external: &str) -> Option<bool> {
    Some(match package {
        "cabochon-currency" => currency(module, external),
        "cabochon-store" => store(module, external),
        "cabochon-clerestory-hosted" => desktop(module, external),
        "cabochon-hello-window" => sample_dependency(module, external),
        "cabochon-desk" => desk(module, external),
        "cabochon-workspace" => workspace(module, external),
        _ => return None,
    })
}

/// Do not let native event delivery or CLI details leak into project edits.
fn desk(module: &str, external: &str) -> bool {
    match external {
        "cabochon-clerestory-hosted" | "cabochon-escutcheon" => module == "window",
        "clap" => matches!(module, "options" | "output"),
        "cap-std" => module == "options",
        "monotony" => module == "route",
        "serde_json" => matches!(module, "placement" | "window"),
        _ => true,
    }
}

#[rstest::rstest]
#[case("cabochon-clerestory-hosted")]
#[case("cap-std")]
#[case("clap")]
#[case("serde_json")]
fn reject_desk_leaks(#[case] name: &str) {
    let aliases = super::Aliases::from([("dep".into(), name.into())]);
    let findings = super::evaluate("cabochon-desk", "project", &aliases, "use dep::Thing;")
        .expect("valid probe");
    assert!(!findings.is_empty(), "accepted {name} in project commands");
}

/// Keep token spelling private to the envelope adapter.
fn workspace(module: &str, external: &str) -> bool {
    match external {
        "logos" | "chumsky" | "inventory" => matches!(module, "editors" | "formula"),
        "png" | "sha2" | "cabochon-lapidary" | "cabochon-burin" | "cabochon-fonts" => {
            module == "page"
        }
        "cabochon-escutcheon" | "cabochon-clerestory-hosted" | "cabochon-clerestory" => {
            matches!(module, "window" | "panel")
        }
        "cabochon-runtime" | "cabochon-currency" | "monotony" => module == "formula",
        "metrics" | "metrics-util" => module == "evaluate",
        "hex" => module == "wire",
        "thiserror" => module == "main",
        _ => true,
    }
}

#[rstest::rstest]
fn reject_workspace_leaks() {
    let aliases = super::Aliases::from([("dep".into(), "hex".into())]);
    let findings = super::evaluate("cabochon-workspace", "notes", &aliases, "use dep::Thing;")
        .expect("valid probe");
    assert!(!findings.is_empty(), "note policy decoded wire tokens");
}

#[rstest::rstest]
#[case("cabochon-runtime", "panel")]
#[case("monotony", "notes")]
#[case("cabochon-currency", "editors")]
#[case("cabochon-clerestory-hosted", "formula")]
#[case("cabochon-fonts", "window")]
#[case("logos", "panel")]
fn reject_formula_leaks(#[case] name: &str, #[case] module: &str) {
    let aliases = super::Aliases::from([("dep".into(), name.into())]);
    let findings = super::evaluate("cabochon-workspace", module, &aliases, "use dep::Thing;")
        .expect("valid probe");
    assert!(!findings.is_empty(), "accepted {name} inside {module}");
}
