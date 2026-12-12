//! Check exported types in the public rustdoc view, including aliases.

use std::collections::BTreeSet;

use rstest::rstest;
use syn::visit::Visit;

#[path = "support/nested_builds.rs"]
mod nested_builds;

use nested_builds::{Documented, Error};

/// Workspace crates whose types another member may expose. The standard library
/// and the member's own types are always allowed.
fn shares(local: &str, name: &str) -> bool {
    match local {
        "cabochon_clerestory_hosted" => name == "cabochon_clerestory",
        "cabochon_clerestory" => matches!(name, "cabochon_lapidary" | "cabochon_escutcheon"),
        "cabochon_escutcheon" => name == "cabochon_lapidary",
        "cabochon_burin" => name == "cabochon_lapidary",
        _ => false,
    }
}

/// Read fully qualified paths, without interpreting similarly named methods.
fn leaks(api: &public_api::PublicApi, local: &str) -> BTreeSet<String> {
    api.items()
        .filter_map(|item| {
            let rendered = item.to_string();
            let mut words = rendered.split(|c: char| !c.is_alphanumeric() && c != '_' && c != ':');
            words
                .any(|word| {
                    word.trim_start_matches(':')
                        .split_once("::")
                        .is_some_and(|(name, _)| {
                            !matches!(name, "std" | "core" | "alloc" | "Self")
                                && name != local
                                && !shares(local, name)
                        })
                })
                .then_some(rendered)
        })
        .collect()
}

/// These tuple aliases include private wire records hidden by rustdoc.
#[derive(Default)]
struct WireAliases(BTreeSet<String>);

/// Restrict the alias search to trait arguments, including in nested modules.
#[derive(Default)]
struct Conversions(WireAliases);

impl<'ast> Visit<'ast> for Conversions {
    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        let Some((path, _)) = &item.trait_ else {
            return;
        };
        let Some(segment) = path.segments.last() else {
            return;
        };
        if segment.ident == "From" || segment.ident == "TryFrom" {
            self.0.visit_path_arguments(&segment.arguments);
        }
    }
}

impl<'ast> Visit<'ast> for WireAliases {
    fn visit_path_segment(&mut self, segment: &'ast syn::PathSegment) {
        if segment.ident == "PlacedRun" || segment.ident == "Embedding" {
            self.0.insert(segment.ident.to_string());
        }
        syn::visit::visit_path_segment(self, segment);
    }
}

/// Follow nested type arguments without treating private functions as exports.
fn private_wire_conversions(source: &str) -> Result<BTreeSet<String>, syn::Error> {
    let mut conversions = Conversions::default();
    conversions.visit_file(&syn::parse_file(source)?);
    let Conversions(WireAliases(aliases)) = conversions;
    Ok(aliases)
}

/// A cold build would charge its dependencies to the timed suite.
fn warm(build: Documented) -> Result<public_api::PublicApi, Error> {
    if !build.compiled.is_empty() {
        let found = build.compiled;
        return Err(format!("run `make warm-test-builds` first; compiled {found:?}").into());
    }
    Ok(build.api)
}

#[test]
fn a_cold_build_is_rejected() -> Result<(), Error> {
    let mut build = nested_builds::leaking_probe()?;
    build.compiled.push("Checking serde v1.0.229".to_owned());
    let message = warm(build)
        .err()
        .ok_or("accepted a cold build")?
        .to_string();
    if !message.contains("make warm-test-builds") || !message.contains("serde") {
        return Err(format!("name the repair and the dependency: {message}").into());
    }
    Ok(())
}

/// Read the members that the warm-up compiles, so neither list can fall behind.
#[test]
fn substrate_exposes_only_domain_and_standard_types() -> Result<(), Error> {
    let mut leaking = Vec::new();
    for package in nested_builds::MEMBERS {
        let api = warm(nested_builds::member(package)?)?;
        let findings = leaks(&api, &package.replace('-', "_"));
        if !findings.is_empty() {
            leaking.push(format!(
                "move external types behind the {package} adapter: {findings:?}"
            ));
        }
    }
    if leaking.is_empty() {
        return Ok(());
    }
    Err(leaking.join("\n").into())
}

#[test]
fn reject_real_serialization_types() -> Result<(), Error> {
    let findings = leaks(&warm(nested_builds::leaking_probe()?)?, "api_probe");
    for name in ["type api_probe::Leak", "fn api_probe::leak"] {
        if !findings.iter().any(|line| line.contains(name)) {
            return Err(format!("missing {name} in findings: {findings:?}").into());
        }
    }
    Ok(())
}

#[rstest]
fn keep_private_wire_aliases_out_of_conversion_traits() {
    let source = include_str!("../crates/cabochon-lapidary/src/document/wire/tree.rs");
    let findings = private_wire_conversions(source).expect("parse wire conversions");
    assert!(
        findings.is_empty(),
        "wire aliases escaped through conversion traits: {findings:?}"
    );
    let reverted = r"
type PlacedRun = (u32, Hidden);
type Embedding = (u32, Hidden);
struct Hidden;
pub struct Public;
impl TryFrom<PlacedRun> for Public { type Error = (); fn try_from(_: PlacedRun) -> Result<Self, ()> { Ok(Self) } }
impl TryFrom<Embedding> for Public { type Error = (); fn try_from(_: Embedding) -> Result<Self, ()> { Ok(Self) } }
";
    assert_eq!(
        private_wire_conversions(reverted).expect("parse regressed conversions"),
        BTreeSet::from(["PlacedRun".into(), "Embedding".into()]),
        "reintroduced conversion impls must be detected"
    );
}
