//! Enforce proof hygiene in the entry point and every production kernel, and
//! keep the proof entry point tied to the kernel that Cargo compiles.

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use proc_macro2::{TokenStream, TokenTree};
use rstest::rstest;

/// Inspect nested attributes and macro bodies without matching comments
/// or literal strings. A missing proof body cannot pass as a trusted lemma.
fn forbidden(tokens: TokenStream) -> Vec<String> {
    let mut findings = Vec::new();
    for token in tokens {
        match token {
            TokenTree::Group(group) => findings.extend(forbidden(group.stream())),
            TokenTree::Ident(name) => {
                let word = name.to_string();
                let normalized = word.trim_start_matches("r#");
                if matches!(
                    normalized,
                    "assume"
                        | "admit"
                        | "assume_specification"
                        | "external_body"
                        | "external"
                        | "axiom"
                        | "admit_spec"
                ) {
                    findings.push(word);
                }
            }
            _ => {}
        }
    }
    findings
}

#[rstest]
#[case("verus!{proof fn f(){assume(false);}}")]
#[case("verus!{proof fn f(){admit();}}")]
#[case("verus!{assume_specification[f]();}")]
#[case("#[verifier::external_body] fn f(){}")]
#[case("#[verifier(external_body)] fn f(){}")]
#[case("#[verifier::external] fn f(){}")]
fn seeded_shortcuts(#[case] source: &str) {
    let tokens = source.parse().expect("tokenize probe");
    assert_eq!(
        forbidden(tokens).len(),
        1,
        "missed proof shortcut in {source}"
    );
}

#[test]
fn comments_cannot_trigger_findings() {
    let tokens = "/* assume(false); */ fn f(){}"
        .parse()
        .expect("tokenize comment");
    assert!(forbidden(tokens).is_empty(), "comment treated as proof");
}

/// A source file divided by whether Verus reads the code.
#[derive(Default)]
struct Division {
    /// Bodies of `verus!` invocations.
    proved: Vec<TokenStream>,
    /// Whether a function or implementation appears anywhere else.
    has_unverified_function: bool,
}

impl Division {
    /// Search nested groups, such as module bodies, outside `verus!`.
    fn read(&mut self, tokens: TokenStream) {
        let mut trailing = [None, None];
        for token in tokens {
            match &token {
                TokenTree::Group(group)
                    if trailing == [Some("verus".to_owned()), Some("!".to_owned())] =>
                {
                    self.proved.push(group.stream());
                }
                TokenTree::Group(group) => self.read(group.stream()),
                TokenTree::Ident(name) if name == "fn" || name == "impl" => {
                    self.has_unverified_function = true;
                }
                _ => {}
            }
            let [_, last] = trailing;
            trailing = [last, Some(token.to_string())];
        }
    }
}

/// Search nested groups for a postcondition.
fn has_contract(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Group(group) => has_contract(group.stream()),
        TokenTree::Ident(name) => name == "ensures",
        _ => false,
    })
}

/// A kernel states its contract inside `verus!` and leaves no executable item
/// outside it. Declarations and imports are the only permitted exceptions.
fn check_kernel(source: &str) -> Result<(), String> {
    let tokens: TokenStream = source
        .parse()
        .map_err(|error| format!("tokenize: {error}"))?;
    let mut division = Division::default();
    division.read(tokens);
    if division.has_unverified_function {
        return Err("move every function inside verus!".to_owned());
    }
    if division.proved.is_empty() {
        return Err("wrap the kernel in verus!".to_owned());
    }
    if !division.proved.into_iter().any(has_contract) {
        return Err("state the kernel contract with ensures".to_owned());
    }
    Ok(())
}

/// Production kernels verified from their only source.
const KERNELS: [&str; 8] = [
    "damage.rs",
    "decimal/grammar.rs",
    "decimal/mod.rs",
    "device.rs",
    "hit.rs",
    "lattice.rs",
    "transform.rs",
    "winding.rs",
];

/// List Rust sources below a directory, relative to it.
fn rust_sources(root: &Dir, prefix: &Utf8Path) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in root.entries()? {
        let item = entry?;
        let name = item.file_name()?;
        if item.file_type()?.is_dir() {
            found.extend(rust_sources(&item.open_dir()?, &prefix.join(name))?);
        } else if Utf8Path::new(&name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
        {
            found.push(prefix.join(name).into_string());
        }
    }
    found.sort();
    Ok(found)
}

#[rstest]
#[case("fn f(){}", "move every function inside verus!")]
#[case("struct Plain;", "wrap the kernel in verus!")]
#[case("verus!{fn f(){}}", "state the kernel contract with ensures")]
#[case(
    "verus!{fn f() ensures true {}} fn g(){}",
    "move every function inside verus!"
)]
#[case(
    "verus!{fn f() ensures true {}} mod helper{pub fn g(){}}",
    "move every function inside verus!"
)]
#[case(
    "verus!{fn f() ensures true {}} mod a{mod b{impl S{}}}",
    "move every function inside verus!"
)]
fn incomplete_kernels_fail(#[case] source: &str, #[case] repair: &str) {
    assert_eq!(
        check_kernel(source),
        Err(repair.to_owned()),
        "wrong finding for {source}"
    );
}

#[rstest]
#[case("use vstd::prelude::*; verus!{impl S{fn f() ensures true {}}}")]
#[case("mod inner{verus!{fn f() ensures true {}}}")]
fn verified_kernels_pass(#[case] source: &str) {
    assert_eq!(check_kernel(source), Ok(()), "rejected {source}");
}

#[test]
fn proof_modules_have_no_trusted_shortcuts() -> Result<(), Box<dyn std::error::Error>> {
    let root = Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"), ambient_authority())?;
    let proofs = root.open_dir("verus")?;
    let kernel = root.open_dir("crates/cabochon-lapidary/src/kernel")?;
    for dir in [&proofs, &kernel] {
        for name in rust_sources(dir, Utf8Path::new(""))? {
            let violations = forbidden(dir.read_to_string(&name)?.parse()?);
            if !violations.is_empty() {
                return Err(format!("C8 proof shortcuts in {name}: {violations:?}").into());
            }
        }
    }
    let entries = rust_sources(&proofs, Utf8Path::new(""))?;
    if entries != ["lapidary_proofs.rs"] {
        return Err(format!("review the proof entry points: {entries:?}").into());
    }
    let mut kernels = rust_sources(&kernel, Utf8Path::new(""))?;
    kernels.retain(|name| name != "mod.rs");
    if kernels != KERNELS {
        return Err(format!("review the kernel inventory: {kernels:?}").into());
    }
    for name in kernels {
        check_kernel(&kernel.read_to_string(&name)?)
            .map_err(|repair| format!("{name}: {repair}"))?;
    }
    Ok(())
}

/// Collect the module declarations of a source file.
fn modules(source: syn::File) -> Vec<syn::ItemMod> {
    let items = source.items.into_iter();
    items
        .filter_map(|item| match item {
            syn::Item::Mod(module) => Some(module),
            _ => None,
        })
        .collect()
}

/// Read a literal `#[path]` override.
fn location(attribute: &syn::Attribute) -> Option<String> {
    let pair = attribute.meta.require_name_value().ok()?;
    let syn::Expr::Lit(value) = &pair.value else {
        return None;
    };
    let syn::Lit::Str(path) = &value.lit else {
        return None;
    };
    pair.path.is_ident("path").then(|| path.value())
}

/// Verus must read the files that Cargo compiles, never a separate copy.
#[test]
fn proofs_and_production_share_one_source() {
    let source = syn::parse_file(include_str!("../verus/lapidary_proofs.rs"));
    let entry = modules(source.expect("parse the proof entry point"));
    let paths: Vec<_> = entry
        .iter()
        .filter(|module| module.ident == "kernel" && module.content.is_none())
        .flat_map(|module| module.attrs.iter().filter_map(location))
        .collect();
    assert_eq!(
        paths,
        ["../crates/cabochon-lapidary/src/kernel/mod.rs"],
        "the proof entry point must include the production kernel"
    );
}

/// A conditional declaration could hide a kernel from one of the tools.
#[test]
fn kernels_are_compiled_unconditionally() {
    let source = syn::parse_file(include_str!(
        "../crates/cabochon-lapidary/src/kernel/mod.rs"
    ));
    let shared = modules(source.expect("parse the kernel root"));
    let declared: Vec<_> = shared
        .iter()
        .filter(|module| module.attrs.is_empty())
        .map(|module| module.ident.to_string())
        .collect();
    let expected = [
        "damage",
        "decimal",
        "device",
        "hit",
        "lattice",
        "transform",
        "winding",
    ];
    assert_eq!(declared, expected, "both tools must compile every kernel");
}

/// The `vstd` release carries the date of the matching verifier.
#[test]
fn proof_library_matches_the_pinned_verifier() -> Result<(), Box<dyn std::error::Error>> {
    let manifest: toml::Value = toml::from_str(include_str!("../Cargo.toml"))?;
    let library = manifest
        .get("workspace")
        .and_then(|value| value.get("dependencies"))
        .and_then(|value| value.get("vstd"))
        .and_then(toml::Value::as_str)
        .ok_or("missing vstd requirement")?;
    let date = include_str!("../tools/verus/VERSION")
        .trim()
        .split('.')
        .skip(1)
        .take(3)
        .collect::<Vec<_>>()
        .join("-");
    if !library.starts_with(&format!("=0.0.0-{date}-")) {
        return Err(format!("pin vstd exactly to the {date} verifier, found {library}").into());
    }
    Ok(())
}
