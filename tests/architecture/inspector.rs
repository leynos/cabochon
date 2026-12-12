//! Find imports and qualified paths that break the module ownership rules.

use std::collections::{BTreeMap, BTreeSet};

use syn::{
    Attribute,
    Item,
    UseTree,
    visit::{self, Visit},
};

use super::{modules, ownership};

/// Package names keyed by the identifiers Rust source actually imports.
pub(crate) type Aliases = BTreeMap<String, String>;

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
    /// Check imports and qualified paths without restricting local bindings.
    fn adapter(&mut self, ident: &syn::Ident) {
        let is_policy =
            self.package == "cabochon-clerestory" && !modules::owns("shell", self.module);
        if is_policy && ident == "headless" {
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

    fn visit_use_tree(&mut self, tree: &'ast UseTree) {
        match tree {
            UseTree::Path(path) => self.adapter(&path.ident),
            UseTree::Name(name) => self.adapter(&name.ident),
            UseTree::Rename(rename) => self.adapter(&rename.ident),
            UseTree::Glob(_) | UseTree::Group(_) => {}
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
pub(crate) fn evaluate(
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
