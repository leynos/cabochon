//! Inspect module imports and qualified paths, resolving Cargo package aliases.

#[path = "architecture/modules.rs"]
mod modules;
#[path = "architecture/ownership.rs"]
mod ownership;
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

/// Apply the shared ownership table. A package missing from the table fails
/// here as well as in the crate-level guard. Development dependencies never
/// appear outside test-only modules.
fn is_permitted(package: &str, module: &str, external: &str) -> bool {
    ownership::upper_layer(package, external).is_none()
        && ownership::permitted(package).is_ok_and(|rows| {
            rows.iter().any(|(name, owners)| {
                *name == external
                    && (owners.is_empty()
                        || owners.iter().any(|owner| modules::owns(owner, module)))
            })
        })
}

/// File-scoped observations. Test modules are excluded before descent.
struct Inspector<'a> {
    /// Workspace member being checked.
    package: &'a str,
    /// Module path below the crate root, such as `backend/vello`.
    module: &'a str,
    /// Resolved dependency names.
    aliases: &'a Aliases,
    /// Distinct repair hints.
    issues: BTreeSet<String>,
    /// True within a test-only item.
    testing: bool,
}

impl Inspector<'_> {
    /// Translate a source identifier using the actual Cargo dependency name.
    fn first(&mut self, ident: &syn::Ident) {
        let name = ident.to_string();
        let Some(real) = self.aliases.get(name.trim_start_matches("r#")) else {
            return;
        };
        if !is_permitted(self.package, self.module, real) {
            self.issues
                .insert(format!("move {real} behind its permitted adapter"));
        }
    }

    /// Record forbidden floating-point lint expectations outside adapters.
    fn inspect_float_expectation(&mut self, attr: &Attribute) {
        if !attr.path().is_ident("expect") || modules::is_float_boundary(self.package, self.module)
        {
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

/// Confine a test-only attribute to the node that carries it. Otherwise a
/// test-only method would exempt the production methods that follow it.
macro_rules! confine_test_configuration {
    ($($visitor:ident: $node:ty),+ $(,)?) => {
        $(fn $visitor(&mut self, node: $node) {
            let prior = self.testing;
            visit::$visitor(self, node);
            self.testing = prior;
        })+
    };
}

impl<'ast> Visit<'ast> for Inspector<'_> {
    confine_test_configuration! {
        visit_item: &'ast Item,
        visit_impl_item: &'ast syn::ImplItem,
        visit_trait_item: &'ast syn::TraitItem,
        visit_foreign_item: &'ast syn::ForeignItem,
        visit_field: &'ast syn::Field,
        visit_variant: &'ast syn::Variant,
        visit_stmt: &'ast syn::Stmt,
        visit_arm: &'ast syn::Arm,
        visit_expr: &'ast syn::Expr,
        visit_field_value: &'ast syn::FieldValue,
        visit_field_pat: &'ast syn::FieldPat,
        visit_fn_arg: &'ast syn::FnArg,
        visit_generic_param: &'ast syn::GenericParam,
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        for attr in &item.attrs {
            self.visit_attribute(attr);
        }
        if !self.testing {
            self.roots(&item.tree);
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        if !self.testing
            && let Some(first) = path.segments.first()
        {
            self.first(&first.ident);
        }
        visit::visit_path(self, path);
    }

    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        if is_test_configuration(attr) {
            self.testing = true;
        }
        if !self.testing {
            self.inspect_float_expectation(attr);
        }
    }
}

/// Identify an attribute that excludes its item from production checks.
fn is_test_configuration(attr: &Attribute) -> bool {
    attr.path().is_ident("cfg")
        && attr
            .parse_args::<syn::Ident>()
            .is_ok_and(|value| value == "test")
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
        } else if child.extension() == Some("rs") {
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
            let module = file.trim_start_matches("./").trim_end_matches(".rs");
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

/// A stale row would silently stop protecting a renamed adapter.
#[test]
fn owning_modules_exist() -> Result<(), Error> {
    let root = Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"), ambient_authority())?;
    for package in ownership::members() {
        let owners = ownership::permitted(package)?
            .iter()
            .flat_map(|(_, owners)| owners.iter());
        let missing: Vec<_> = owners
            .map(|owner| format!("crates/{package}/src/{owner}"))
            .filter(|module| {
                !root.exists(format!("{module}/mod.rs")) && !root.exists(format!("{module}.rs"))
            })
            .collect();
        if !missing.is_empty() {
            return Err(format!("update the ownership table: missing {missing:?}").into());
        }
    }
    Ok(())
}

#[rstest]
#[case("use serde::Serialize;", "serde")]
#[case("fn f(){serde_json::to_string(&42);}", "serde_json")]
#[case("use {other::X,wire::Y};", "serde")]
#[case("use vstd::prelude::*;", "vstd")]
#[case("#[expect(clippy::float_arithmetic)] fn f(){}", "float_arithmetic")]
#[case(
    "impl S{#[cfg(test)] fn t(){} fn f(){serde_json::to_string(&42);}}",
    "serde_json"
)]
#[case(
    "trait T{#[cfg(test)] fn t(); fn f(){serde_json::to_string(&42);}}",
    "serde_json"
)]
#[case("struct S{#[cfg(test)] a:u8,b:serde::Value}", "serde")]
#[case("enum E{#[cfg(test)] A,B(serde::Value)}", "serde")]
#[case(
    "fn f(){#[cfg(test)] let a=1;serde_json::to_string(&42);}",
    "serde_json"
)]
#[case(
    "fn f(){match 1{#[cfg(test)] 0=>{},_=>serde_json::flush()}}",
    "serde_json"
)]
#[case("fn f(#[cfg(test)] a:u8,b:serde::Value){}", "serde")]
#[case("fn f(){S{#[cfg(test)] a:1,b:serde::VALUE};}", "serde")]
fn rejects_misplaced_dependency(#[case] source: &str, #[case] expected: &str) {
    let aliases = Aliases::from([
        ("wire".into(), "serde".into()),
        ("serde".into(), "serde".into()),
        ("serde_json".into(), "serde_json".into()),
        ("vstd".into(), "vstd".into()),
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
    let aliases = Aliases::from([
        ("serde".into(), "serde".into()),
        ("vstd".into(), "vstd".into()),
    ]);
    for (module, source) in [
        ("document", "use serde::Serialize;"),
        ("kernel", "use vstd::prelude::*;"),
        ("scene", "#[cfg(test)] mod tests { use serde::Serialize; }"),
        (
            "scene",
            "impl S { fn f() {} #[cfg(test)] fn t() { serde::f(); } }",
        ),
        ("scene", "struct S { #[cfg(test)] a: serde::Value }"),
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
#[case("use serde::Serialize;", true)]
#[case("#![cfg(test)] use serde::Serialize;", false)]
fn module_configuration_controls_import_checks(
    #[case] source: &str,
    #[case] forbidden: bool,
) -> Result<(), Error> {
    let temp = tempfile::tempdir()?;
    let root = Dir::open_ambient_dir(
        Utf8Path::from_path(temp.path()).ok_or("fixture path")?,
        ambient_authority(),
    )?;
    root.write("tests.rs", source)?;
    let files = sources(&root, Utf8Path::new("."))?;
    let aliases = Aliases::from([("serde".into(), "serde".into())]);
    let mut findings = BTreeSet::new();
    for text in files.values() {
        findings.extend(evaluate("cabochon-lapidary", "scene", &aliases, text)?);
    }
    if findings.is_empty() == forbidden {
        return Err(format!("unexpected diagnostics for {source}: {findings:?}").into());
    }
    Ok(())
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
#[case("document", true)]
#[case("document/wire/tree", true)]
#[case("documentation", false)]
#[case("scene/document", false)]
fn a_module_owns_only_what_lies_beneath_it(#[case] module: &str, #[case] owned: bool) {
    assert_eq!(
        modules::owns("document", module),
        owned,
        "wrong owner for {module}"
    );
}
