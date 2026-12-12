//! Keep provider, runtime and host dependencies outside the substrate.

#[path = "architecture/ownership.rs"]
mod ownership;
#[path = "architecture/rules.rs"]
mod rules;

use std::collections::BTreeSet;

use cargo_metadata::DependencyKind;
use rstest::rstest;

/// Check production edges by real package name. For example, importing the
/// testkit as a build dependency in Lapidary is still a forbidden edge.
fn check_edges(package: &str, actual: &BTreeSet<&str>) -> Result<(), String> {
    if let Some((name, layer)) = actual
        .iter()
        .find_map(|name| ownership::upper_layer(package, name).map(|layer| (name, layer)))
    {
        return Err(format!(
            "move {name} out of {package}: the substrate must not depend on the {layer} layer"
        ));
    }
    let expected: BTreeSet<_> = ownership::permitted(package)?
        .iter()
        .map(|(name, _)| *name)
        .collect();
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
        ownership::members().collect(),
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

/// The permitted Lapidary edges plus one seeded violation.
fn lapidary_edges_with(name: &str) -> BTreeSet<&str> {
    let rows = ownership::permitted("cabochon-lapidary").expect("Lapidary policy");
    rows.iter()
        .map(|(dependency, _)| *dependency)
        .chain([name])
        .collect()
}

#[rstest]
#[case("cabochon-substrate-testkit")]
#[case("other-renderer")]
fn unlisted_dependencies_name_the_rule_to_repair(#[case] name: &str) {
    let error = check_edges("cabochon-lapidary", &lapidary_edges_with(name))
        .expect_err("unexpected dependency accepted");
    assert!(
        error.contains(name) && error.contains("cabochon-lapidary dependency allow-list"),
        "missing dependency or policy in {error}"
    );
}

#[rstest]
#[case("cabochon-enfilade", "enfilade")]
#[case("cabochon-runtime", "runtime")]
#[case("portal-client", "portal")]
fn upper_layers_stay_out_of_the_substrate(#[case] name: &str, #[case] layer: &str) {
    for package in ownership::members().filter(|member| ownership::is_substrate(member)) {
        let error = check_edges(package, &BTreeSet::from([name]))
            .expect_err("upper-layer dependency accepted");
        assert!(
            error.contains(name) && error.contains(&format!("the {layer} layer")),
            "missing dependency or layer in {error}"
        );
    }
}

#[test]
fn missing_edges_and_unknown_members_fail() {
    assert!(
        check_edges("cabochon-lapidary", &BTreeSet::new()).is_err(),
        "an empty metadata read must not satisfy the policy"
    );
    assert_eq!(
        check_edges("new-member", &BTreeSet::new()),
        Err("add a dependency policy for new-member".to_owned()),
        "a new member needs its own policy"
    );
}

#[rstest]
#[case("cabochon-lapidary", true)]
#[case("cabochon-substrate-testkit", true)]
#[case("new-member", true)]
#[case("cabochon-enfilade", false)]
#[case("cabochon-runtime", false)]
fn only_named_members_sit_above_the_substrate(#[case] package: &str, #[case] substrate: bool) {
    assert_eq!(
        ownership::is_substrate(package),
        substrate,
        "wrong layer for {package}"
    );
}

/// The exemption admits only the edges in the table.
#[test]
fn the_graph_does_not_depend_on_the_runtime() {
    let error = check_edges("cabochon-enfilade", &BTreeSet::from(["cabochon-runtime"]))
        .expect_err("reversed dependency accepted");
    assert!(
        error.contains("cabochon-enfilade dependency allow-list"),
        "missing policy in {error}"
    );
}
