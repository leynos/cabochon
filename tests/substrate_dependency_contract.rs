//! Keep provider, runtime and host dependencies outside the substrate.

#[path = "architecture/rules.rs"]
mod rules;

use std::collections::BTreeSet;

use cargo_metadata::DependencyKind;
use rstest::rstest;

/// Check production edges by real package name. For example, importing the
/// testkit as a build dependency in Lapidary is still a forbidden edge.
fn check_edges(package: &str, actual: &BTreeSet<&str>) -> Result<(), String> {
    let expected = match package {
        "cabochon" | "cabochon-fonts" => BTreeSet::new(),
        "cabochon-hello-window" => sample_edges(),
        "cabochon-store" => store_edges(),
        "cabochon-currency" => currency_edges(),
        "cabochon-desk" => desk_edges(),
        "cabochon-workspace" => workspace_edges(),
        "cabochon-clerestory-hosted" => host_edges(),
        "cabochon-clerestory" => BTreeSet::from([
            "unicode-segmentation",
            "cabochon-lapidary",
            "cabochon-escutcheon",
            "metrics",
            "tracing",
            "thiserror",
        ]),
        "cabochon-escutcheon" => BTreeSet::from([
            "cabochon-lapidary",
            "fluent-bundle",
            "fluent-pseudo",
            "unic-langid",
            "metrics",
            "tracing",
            "usvg",
            "kdl",
            "cap-std",
            "camino",
            "thiserror",
        ]),
        "cabochon-burin" => BTreeSet::from([
            "cabochon-lapidary",
            "vello_cpu",
            "krilla",
            "fearless_simd",
            "png",
            "serde",
            "serde_json",
            "bytebudget",
            "metrics",
            "monotony",
            "tracing",
            "fontique",
            "parley",
            "skrifa",
            "thiserror",
            "unicode-segmentation",
        ]),
        "cabochon-substrate-testkit" => {
            BTreeSet::from(["cabochon-lapidary", "unicode-segmentation"])
        }
        "cabochon-enfilade" => BTreeSet::from(["nutype", "the-newtype", "thiserror"]),
        "cabochon-provider-testkit" => BTreeSet::from(["cabochon-enfilade", "thiserror"]),
        "cabochon-runtime" => BTreeSet::from([
            "cabochon-enfilade",
            "inventory",
            "monotony",
            "newt-hype",
            "nutype",
            "thiserror",
            "tracing",
        ]),
        "cabochon-lapidary" => BTreeSet::from(["base64", "serde", "serde_json", "thiserror"]),
        _ => return Err(format!("add a dependency policy for {package}")),
    };
    if *actual != expected {
        return Err(format!(
            "review the {package} dependency allow-list: expected {expected:?}, found {actual:?}"
        ));
    }
    Ok(())
}

#[test]
fn workspace_respects_substrate_boundaries() {
    let metadata = rules::workspace().expect("read locked workspace metadata");
    let packages = metadata.workspace_packages();
    let names: BTreeSet<_> = packages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        BTreeSet::from([
            "cabochon",
            "cabochon-burin",
            "cabochon-clerestory",
            "cabochon-clerestory-hosted",
            "cabochon-hello-window",
            "cabochon-escutcheon",
            "cabochon-fonts",
            "cabochon-enfilade",
            "cabochon-lapidary",
            "cabochon-provider-testkit",
            "cabochon-runtime",
            "cabochon-store",
            "cabochon-currency",
            "cabochon-desk",
            "cabochon-workspace",
            "cabochon-substrate-testkit"
        ]),
        "every workspace member needs an explicit dependency policy"
    );
    for package in packages {
        let edges = package
            .dependencies
            .iter()
            .filter(|dep| dep.kind != DependencyKind::Development)
            .map(|dep| dep.name.as_str())
            .collect();
        check_edges(package.name.as_str(), &edges).expect("check dependency direction");
    }
}

#[rstest]
#[case("cabochon-enfilade")]
#[case("cabochon-substrate-testkit")]
#[case("other-renderer")]
fn unlisted_dependencies_name_the_rule_to_repair(#[case] name: &str) {
    let edges = BTreeSet::from(["base64", "serde", "serde_json", "thiserror", name]);
    let error =
        check_edges("cabochon-lapidary", &edges).expect_err("unexpected dependency accepted");
    assert!(
        error.contains(name) && error.contains("cabochon-lapidary dependency allow-list"),
        "missing dependency or policy in {error}"
    );
}

/// Boundary dependencies of the substrate-only sample application.
fn sample_edges() -> BTreeSet<&'static str> {
    BTreeSet::from([
        "logos",
        "chumsky",
        "cabochon-burin",
        "cabochon-clerestory",
        "cabochon-clerestory-hosted",
        "cabochon-escutcheon",
        "cabochon-lapidary",
        "cabochon-fonts",
        "camino",
        "cap-std",
        "cap-tempfile",
        "clap",
        "mockable",
        "serde",
        "serde_json",
        "tracing",
        "tracing-subscriber",
        "rustix",
    ])
}

/// Desktop bindings confined to the hosted adapter.
fn host_edges() -> BTreeSet<&'static str> {
    BTreeSet::from([
        "cabochon-clerestory",
        "cabochon-burin",
        "cabochon-lapidary",
        "thiserror",
        "tracing",
        "winit",
        "softbuffer",
        "accesskit",
        "accesskit_winit",
    ])
}

/// Explicit storage and wire-format adapters for portable history.
fn store_edges() -> BTreeSet<&'static str> {
    BTreeSet::from([
        "redb",
        "cabochon-enfilade",
        "cap-std",
        "bytebudget",
        "base64",
        "sha2",
        "serde",
        "serde_json",
        "serde_path_to_error",
        "memchr",
        "uuid",
        "thiserror",
    ])
}

/// Projection ends at a scene. The application supplies output devices.
fn currency_edges() -> BTreeSet<&'static str> {
    BTreeSet::from([
        "cabochon-enfilade",
        "cabochon-runtime",
        "cabochon-store",
        "cabochon-lapidary",
        "chumsky",
        "logos",
        "monotony",
        "nutype",
        "serde",
        "serde_json",
        "thiserror",
    ])
}

/// The desk composes the runtime, project and desktop substrates.
fn desk_edges() -> BTreeSet<&'static str> {
    BTreeSet::from([
        "cabochon-burin",
        "cabochon-clerestory",
        "cabochon-clerestory-hosted",
        "cabochon-currency",
        "cabochon-enfilade",
        "cabochon-escutcheon",
        "cabochon-fonts",
        "cabochon-lapidary",
        "cabochon-runtime",
        "cabochon-store",
        "cap-std",
        "clap",
        "hex",
        "monotony",
        "serde",
        "serde_json",
        "thiserror",
    ])
}

/// Workspace commands compose the coordinator and provider envelopes.
fn workspace_edges() -> BTreeSet<&'static str> {
    BTreeSet::from([
        "inventory",
        "chumsky",
        "logos",
        "cabochon-burin",
        "cabochon-clerestory",
        "cabochon-clerestory-hosted",
        "cabochon-lapidary",
        "cabochon-escutcheon",
        "cabochon-fonts",
        "sha2",
        "png",
        "metrics",
        "metrics-util",
        "cabochon-currency",
        "cabochon-runtime",
        "monotony",
        "cabochon-store",
        "cabochon-enfilade",
        "serde",
        "serde_json",
        "hex",
        "thiserror",
    ])
}
