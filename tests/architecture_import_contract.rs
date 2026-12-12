//! Inspect module imports and qualified paths, resolving Cargo package aliases.

#[path = "architecture/applications.rs"]
mod applications;
#[path = "architecture/rules.rs"]
mod rules;

use std::collections::{BTreeMap, BTreeSet};

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use syn::{
    Attribute,
    Item,
    UseTree,
    visit::{self, Visit},
};

/// Package names keyed by the identifiers Rust source actually imports.
type Aliases = BTreeMap<String, String>;
/// Keep parse and gathering errors separate from actionable findings.
type Error = Box<dyn std::error::Error>;

/// The Lapidary model is free of serialization and proof-specific types.
fn permitted(package: &str, module: &str, external: &str) -> bool {
    if package == "cabochon-currency" {
        return applications::currency(module, external);
    }
    if package == "cabochon-store" {
        return applications::store(module, external);
    }
    if package == "cabochon-clerestory-hosted" {
        return applications::desktop(module, external);
    }
    if package == "cabochon-hello-window" {
        return applications::sample_dependency(module, external);
    }
    if package == "cabochon-clerestory" {
        return session_dependency(module, external);
    }
    if package == "cabochon-escutcheon" {
        return resource_dependency(module, external);
    }
    if package == "cabochon-fonts" {
        return false;
    }
    if package == "cabochon-burin" {
        return match external {
            "cabochon-lapidary" | "thiserror" => true,
            "parley" | "fontique" | "skrifa" | "unicode-segmentation" => {
                module.starts_with("text/")
            }
            "serde" | "serde_json" | "bytebudget" => module == "wire",
            "metrics" | "monotony" | "tracing" => module == "observe",
            "png" => module == "image",
            "krilla" => module == "backend/krilla" || module.starts_with("backend/krilla/"),
            "vello_cpu" | "fearless_simd" => {
                module == "backend/vello" || module.starts_with("backend/vello/")
            }
            _ => false,
        };
    }
    if package != "cabochon-lapidary" {
        return true;
    }
    match external {
        "serde" | "serde_json" | "base64" => module == "document",
        "vstd" | "verus_builtin_macros" => module == "kernel",
        "thiserror" => true,
        _ => false,
    }
}

/// File-scoped observations. Test modules are excluded before descent.
struct Inspector<'a> {
    /// Workspace member being checked.
    package: &'a str,
    /// First module below the crate root.
    module: &'a str,
    /// Resolved dependency names.
    aliases: &'a Aliases,
    /// Distinct repair hints.
    issues: BTreeSet<String>,
    /// True within a test-only item.
    testing: bool,
}

impl Inspector<'_> {
    /// Check imports and qualified paths without restricting local bindings.
    fn adapter(&mut self, ident: &syn::Ident) {
        let policy = self.package == "cabochon-clerestory" && self.module != "shell";
        if policy && ident == "headless" {
            self.issues
                .insert("keep the reference shell outside application policy".to_owned());
        }
    }

    /// Translate a source identifier using the actual Cargo dependency name.
    fn first(&mut self, ident: &syn::Ident) {
        let name = ident.to_string();
        let Some(real) = self.aliases.get(name.trim_start_matches("r#")) else {
            return;
        };
        if !permitted(self.package, self.module, real) {
            self.issues
                .insert(format!("move {real} behind its permitted adapter"));
        }
    }

    /// A grouped import can name several independent external crates.
    fn roots(&mut self, tree: &UseTree) {
        match tree {
            UseTree::Path(path) => self.first(&path.ident),
            UseTree::Name(name) => self.first(&name.ident),
            UseTree::Rename(rename) => self.first(&rename.ident),
            UseTree::Glob(_) => {}
            UseTree::Group(group) => {
                for item in &group.items {
                    self.roots(item);
                }
            }
        }
    }
}

impl<'ast> Visit<'ast> for Inspector<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let prior = self.testing;
        visit::visit_item(self, item);
        self.testing = prior;
    }

    fn visit_use_tree(&mut self, tree: &'ast UseTree) {
        match tree {
            UseTree::Path(v) => self.adapter(&v.ident),
            UseTree::Name(v) => self.adapter(&v.ident),
            UseTree::Rename(v) => self.adapter(&v.ident),
            _ => {}
        }
        visit::visit_use_tree(self, tree);
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        for attr in &item.attrs {
            self.visit_attribute(attr);
        }
        if !self.testing {
            self.roots(&item.tree);
            self.visit_use_tree(&item.tree);
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        // A bare expression may be a local variable, as in a PNG payload.
        // Import trees are handled separately, including single-segment uses.
        let qualified = path.leading_colon.is_some() || path.segments.len() > 1;
        if !self.testing && qualified {
            for segment in &path.segments {
                self.adapter(&segment.ident);
            }
            if let Some(first) = path.segments.first() {
                self.first(&first.ident);
            }
        }
        visit::visit_path(self, path);
    }

    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        if attr.path().is_ident("cfg") && attr.parse_args::<syn::Ident>().is_ok_and(|v| v == "test")
        {
            self.testing = true;
        }
        if self.testing || !attr.path().is_ident("expect") {
            return;
        }
        if matches!(
            (self.package, self.module),
            ("cabochon-burin", "float_boundary")
                | ("cabochon-escutcheon", "icon/float_boundary")
                | ("cabochon-clerestory-hosted", "event_loop/float_boundary")
        ) {
            return;
        }
        let syn::Meta::List(meta) = &attr.meta else {
            return;
        };
        for token in meta.tokens.clone() {
            if let proc_macro2::TokenTree::Ident(name) = token
                && forbidden_float(&name.to_string())
            {
                self.issues
                    .insert(format!("move {name} to an explicit float boundary"));
            }
        }
    }
}

/// The scene model never owns floating-point conversions.
fn forbidden_float(word: &str) -> bool {
    matches!(
        word,
        "float_arithmetic"
            | "cast_precision_loss"
            | "cast_possible_truncation"
            | "cast_possible_wrap"
            | "cast_sign_loss"
            | "lossy_float_literal"
    )
}

/// Parse failures remain distinct from policy findings.
fn evaluate(
    package: &str,
    module: &str,
    aliases: &Aliases,
    source: &str,
) -> syn::Result<BTreeSet<String>> {
    let mut inspector = Inspector {
        package,
        module,
        aliases,
        issues: BTreeSet::new(),
        testing: false,
    };
    inspector.visit_file(&syn::parse_file(source)?);
    Ok(inspector.issues)
}

/// Gather ordinary Rust modules without following directory symlinks.
fn sources(root: &Dir, path: &Utf8Path) -> Result<BTreeMap<String, String>, Error> {
    let mut output = BTreeMap::new();
    for result in root.read_dir(path)? {
        let entry = result?;
        let name = entry.file_name()?;
        let child = path.join(&name);
        if entry.file_type()?.is_dir() {
            output.extend(sources(root, &child)?);
        } else if child.extension() == Some("rs") && name != "tests.rs" {
            output.insert(child.as_str().to_owned(), root.read_to_string(&child)?);
        }
    }
    Ok(output)
}

#[test]
fn workspace_imports_match_module_ownership() -> Result<(), Error> {
    let metadata = rules::workspace()?;
    let root = Dir::open_ambient_dir(&metadata.workspace_root, ambient_authority())?;
    let mut failed = Vec::new();
    for package in metadata.workspace_packages() {
        let dir = package
            .manifest_path
            .parent()
            .ok_or("missing package root")?
            .strip_prefix(&metadata.workspace_root)?;
        let source = root.open_dir(dir.join("src"))?;
        let aliases = package
            .dependencies
            .iter()
            .map(|dep| {
                let name = dep.rename.as_ref().unwrap_or(&dep.name);
                (name.replace('-', "_"), dep.name.clone())
            })
            .collect();
        for (file, text) in sources(&source, Utf8Path::new("."))? {
            let relative = file.trim_start_matches("./").trim_end_matches(".rs");
            let module = if matches!(
                package.name.as_str(),
                "cabochon-burin"
                    | "cabochon-escutcheon"
                    | "cabochon-hello-window"
                    | "cabochon-clerestory-hosted"
            ) {
                relative
            } else {
                relative.split('/').next().unwrap_or_default()
            };
            for issue in evaluate(package.name.as_str(), module, &aliases, &text)? {
                failed.push(format!("{} {file}: {issue}", package.name));
            }
        }
    }
    if failed.is_empty() {
        return Ok(());
    }
    failed.sort();
    Err(failed.join("\n").into())
}

#[rstest]
#[case("use serde::Serialize;", "serde")]
#[case("fn f(){serde_json::to_string(&42);}", "serde_json")]
#[case("use {other::X,wire::Y};", "serde")]
#[case("#[expect(clippy::float_arithmetic)] fn f(){}", "float_arithmetic")]
fn rejects_misplaced_dependency(#[case] source: &str, #[case] expected: &str) {
    let aliases = Aliases::from([
        ("wire".into(), "serde".into()),
        ("serde".into(), "serde".into()),
        ("serde_json".into(), "serde_json".into()),
    ]);
    let violations =
        evaluate("cabochon-lapidary", "geometry", &aliases, source).expect("parse probe");
    assert!(
        violations.iter().any(|v| v.contains(expected)),
        "missed {expected} in {violations:?}"
    );
}

#[test]
fn accepts_adapter_and_exempts_unit_tests() {
    let aliases = Aliases::from([("serde".into(), "serde".into())]);
    for (module, source) in [
        ("document", "use serde::Serialize;"),
        ("scene", "#[cfg(test)] mod tests { use serde::Serialize; }"),
    ] {
        assert!(
            evaluate("cabochon-lapidary", module, &aliases, source)
                .expect("parse")
                .is_empty(),
            "unexpected violation for {source}"
        );
    }
}

#[rstest]
#[case("cabochon-burin", "backend/krilla")]
#[case("cabochon-fonts", "lib")]
fn rendering_dependencies_have_one_home(#[case] package: &str, #[case] module: &str) {
    let aliases = Aliases::from([("engine".to_owned(), "vello_cpu".to_owned())]);
    let findings = evaluate(package, module, &aliases, "use engine::Pixmap;").expect("parse probe");
    assert!(
        !findings.is_empty(),
        "unexpected Vello access in {package}/{module}"
    );
}

#[rstest]
#[case("fn preview(png: Vec<u8>)->Vec<u8>{png}", true)]
#[case("use png;", false)]
#[case("fn decode(){png::Decoder::new(bytes);}", false)]
fn bare_values_are_not_dependency_paths(#[case] source: &str, #[case] clean: bool) {
    let aliases = Aliases::from([("png".to_owned(), "png".to_owned())]);
    let issues = evaluate("cabochon-burin", "semantic", &aliases, source).expect("parse probe");
    assert_eq!(
        issues.is_empty(),
        clean,
        "unexpected import findings for {source}"
    );
}

#[rstest]
#[case("kdl", "model", "use dep::KdlNode;")]
#[case("cap-std", "parse", "use dep::fs_utf8;")]
#[case("camino", "model", "use dep::Utf8Path;")]
#[case("serde", "parse", "use dep::Serialize;")]
#[case("usvg", "model", "use dep::Tree;")]
#[case("fluent-bundle", "icon", "use dep::FluentResource;")]
#[case("usvg", "icon", "#[expect(clippy::float_arithmetic)] fn f(){}")]
fn reject_resource_leaks(#[case] name: &str, #[case] module: &str, #[case] source: &str) {
    let aliases = Aliases::from([("dep".into(), name.into())]);
    let issues = evaluate("cabochon-escutcheon", module, &aliases, source).expect("parse probe");
    assert!(!issues.is_empty(), "accepted {source} in {module}");
}

/// Constrain resource syntax, localization and I/O to their adapters.
fn resource_dependency(module: &str, external: &str) -> bool {
    let root = module.split('/').next().unwrap_or_default();
    match external {
        "cabochon-lapidary" | "thiserror" => true,
        "cap-std" | "camino" => root == "source" || module == "bin/escutcheon-check",
        "kdl" => root == "parse",
        "usvg" => root == "icon",
        "fluent-bundle" | "fluent-pseudo" | "unic-langid" => root == "l10n",
        "metrics" | "tracing" => root == "observe",
        _ => false,
    }
}

#[rstest]
#[case("use crate::shell::headless::HeadlessShell;")]
#[case("use crate::shell::{headless as host, HostShell};")]
#[case("fn probe() { crate::shell::headless::start(); }")]
fn isolate_headless(#[case] source: &str) {
    let issues =
        evaluate("cabochon-clerestory", "session", &Aliases::new(), source).expect("valid probe");
    assert!(!issues.is_empty(), "accepted adapter dependency {source}");
}

/// Limit grapheme segmentation to the single-line editor.
fn session_dependency(module: &str, external: &str) -> bool {
    match external {
        "unicode-segmentation" => module == "text_input",
        "cabochon-lapidary" | "cabochon-escutcheon" | "thiserror" => true,
        "metrics" | "tracing" => module == "observe",
        _ => false,
    }
}
