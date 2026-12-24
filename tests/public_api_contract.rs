//! Check exported types in the public rustdoc view, including aliases.

use std::collections::BTreeSet;

use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use syn::visit::Visit;

#[path = "support/nested_builds.rs"]
mod nested_builds;

use nested_builds::Error;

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
                            !matches!(name, "std" | "core" | "alloc" | "Self") && name != local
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
fn require_warm_build() -> Result<(), Error> {
    let target = nested_builds::target();
    if Dir::open_ambient_dir(&target, ambient_authority()).is_err() {
        return Err(format!("run `make warm-test-builds` to prepare {target}").into());
    }
    Ok(())
}

#[test]
fn lapidary_exposes_only_domain_and_standard_types() -> Result<(), Error> {
    require_warm_build()?;
    let findings = leaks(&nested_builds::lapidary()?, "cabochon_lapidary");
    if !findings.is_empty() {
        return Err(
            format!("move external types behind the Lapidary adapter: {findings:?}").into(),
        );
    }
    Ok(())
}

#[test]
fn reject_real_serialization_types() -> Result<(), Error> {
    require_warm_build()?;
    let findings = leaks(&nested_builds::leaking_probe()?, "api_probe");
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
