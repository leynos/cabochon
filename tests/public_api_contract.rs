//! Check exported types in the public rustdoc view, including aliases.

use std::collections::BTreeSet;

use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;

/// Preserve metadata, compiler and rustdoc decoding failures.
type Error = Box<dyn std::error::Error>;

/// Admit only standard types and explicitly shared domain contracts.
fn allowed_type(local: &str, name: &str) -> bool {
    if local == name || matches!(name, "std" | "core" | "alloc" | "Self") {
        return true;
    }
    match local {
        "cabochon_clerestory_hosted" => name == "cabochon_clerestory",
        "cabochon_clerestory" => matches!(name, "cabochon_lapidary" | "cabochon_escutcheon"),
        "cabochon_burin" | "cabochon_escutcheon" => name == "cabochon_lapidary",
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
                        .is_some_and(|(name, _)| !allowed_type(local, name))
                })
                .then_some(rendered)
        })
        .collect()
}

/// Use the repository's pinned nightly and an isolated output directory.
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
    // Dependency blanket implementations apply to arbitrary downstream types.
    // They do not represent signatures chosen by the workspace member.
    Ok(public_api::Builder::from_rustdoc_json(json)
        .omit_blanket_impls(true)
        .build()?)
}

#[rstest]
#[case("cabochon-lapidary")]
#[case("cabochon-fonts")]
#[case("cabochon-burin")]
#[case("cabochon-escutcheon")]
#[case("cabochon-clerestory")]
#[case("cabochon-clerestory-hosted")]
fn substrate_exposes_only_domain_and_standard_types(#[case] package: &str) -> Result<(), Error> {
    let manifest = camino::Utf8Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("crates/{package}/Cargo.toml"));
    let api = build(&manifest)?;
    let findings = leaks(&api, &package.replace('-', "_"));
    if !findings.is_empty() {
        return Err(
            format!("move external types behind the {package} adapter: {findings:?}").into(),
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
