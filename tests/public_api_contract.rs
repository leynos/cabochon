//! Check exported types in the public rustdoc view, including aliases.

use std::collections::BTreeSet;

use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use syn::visit::Visit;

/// Preserve metadata, compiler and rustdoc decoding failures.
type Error = Box<dyn std::error::Error>;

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

/// Child builds must not inherit test coverage instrumentation.
fn build(manifest: &camino::Utf8Path) -> Result<public_api::PublicApi, Error> {
    let temp = tempfile::tempdir()?;
    let json = rustdoc_json::Builder::default()
        .manifest_path(manifest)
        .target_dir(temp.path())
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_ENCODED_RUSTFLAGS", "")
        .env("RUSTDOCFLAGS", "")
        .build()?;
    Ok(public_api::Builder::from_rustdoc_json(json).build()?)
}

#[test]
fn lapidary_exposes_only_domain_and_standard_types() -> Result<(), Error> {
    let manifest = camino::Utf8Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("crates/cabochon-lapidary/Cargo.toml");
    let api = build(&manifest)?;
    let findings = leaks(&api, "cabochon_lapidary");
    if !findings.is_empty() {
        return Err(
            format!("move external types behind the Lapidary adapter: {findings:?}").into(),
        );
    }
    Ok(())
}

#[rstest]
fn reject_real_serialization_types() -> Result<(), Error> {
    let temp = tempfile::tempdir()?;
    let root = camino::Utf8Path::from_path(temp.path()).ok_or("temporary path is not UTF-8")?;
    let dir = Dir::open_ambient_dir(root, ambient_authority())?;
    dir.write("Cargo.lock", include_bytes!("../Cargo.lock"))?;
    dir.write(
        "Cargo.toml",
        r#"[package]
name="api-probe"
edition="2024"
version="0.0.0"
[dependencies]
serde="1.0.229"
serde_json="1.0.157"
[lib]
path="lib.rs"
[workspace]
"#,
    )?;
    dir.write(
        "lib.rs",
        r"//! Deliberately expose two adapter details.
pub type Leak=serde_json::Value;
pub fn leak()->serde::de::value::Error { todo!() }
",
    )?;
    let api = build(&root.join("Cargo.toml"))?;
    let findings = leaks(&api, "api_probe");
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
