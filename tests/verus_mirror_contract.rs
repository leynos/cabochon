//! Enforce proof hygiene in every Verus source file at the proof entry point.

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

#[test]
fn proof_modules_have_no_trusted_shortcuts() -> Result<(), Box<dyn std::error::Error>> {
    let root = Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"), ambient_authority())?;
    let proofs = root.open_dir("verus")?;
    let mut checked = Vec::new();
    for entry in proofs.entries()? {
        let name = entry?.file_name()?;
        if !camino::Utf8Path::new(&name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
        {
            continue;
        }
        let source = proofs.read_to_string(&name)?;
        let violations = forbidden(source.parse()?);
        if !violations.is_empty() {
            return Err(format!("C8 proof shortcuts in {name}: {violations:?}").into());
        }
        checked.push(name);
    }
    checked.sort();
    if checked
        != [
            "lapidary_proofs.rs",
            "lapidary_scan.rs",
            "lapidary_winding.rs",
        ]
    {
        return Err(format!("review the proof module inventory: {checked:?}").into());
    }
    Ok(())
}
