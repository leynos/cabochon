//! Keep dependency ownership rules grouped by package and feature boundary.

use super::applications;

/// The package, module and dependency that an import policy evaluates.
pub(super) struct ImportContext<'a> {
    /// Workspace member that contains the import.
    pub(super) package: &'a str,
    /// Containing module path relative to the crate root.
    pub(super) module: &'a str,
    /// Resolved Cargo dependency name.
    pub(super) external: &'a str,
}

/// Decide whether a dependency belongs in the importing package and module.
pub(super) fn permitted(context: &ImportContext<'_>) -> bool {
    match context.package {
        "cabochon-clerestory-hosted" => applications::desktop(context.module, context.external),
        "cabochon-hello-window" => {
            applications::sample_dependency(context.module, context.external)
        }
        "cabochon-clerestory" => session_dependency(context.module, context.external),
        "cabochon-escutcheon" => resource_dependency(context.module, context.external),
        "cabochon-fonts" => false,
        "cabochon-burin" => burin_dependency(context.module, context.external),
        "cabochon-lapidary" => lapidary_dependency(context.module, context.external),
        _ => true,
    }
}

/// Keep text, wire, observation and rendering dependencies in their adapters.
fn burin_dependency(module: &str, external: &str) -> bool {
    match external {
        "cabochon-lapidary" | "thiserror" => true,
        "parley" | "fontique" | "skrifa" | "unicode-segmentation" => module.starts_with("text/"),
        "serde" | "serde_json" | "bytebudget" => module == "wire",
        "metrics" | "monotony" | "tracing" => module == "observe",
        "png" => module == "image",
        "krilla" => module == "backend/krilla" || module.starts_with("backend/krilla/"),
        "vello_cpu" | "fearless_simd" => {
            module == "backend/vello" || module.starts_with("backend/vello/")
        }
        _ => false,
    }
}

/// Keep serialization and proof-specific dependencies outside the scene model.
fn lapidary_dependency(module: &str, external: &str) -> bool {
    match external {
        "serde" | "serde_json" | "base64" => module == "document",
        "vstd" | "verus_builtin_macros" => module == "kernel",
        "thiserror" => true,
        _ => false,
    }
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

/// Limit grapheme segmentation to the single-line editor.
fn session_dependency(module: &str, external: &str) -> bool {
    match external {
        "unicode-segmentation" => module == "text_input",
        "cabochon-lapidary" | "cabochon-escutcheon" | "thiserror" => true,
        "metrics" | "tracing" => module == "observe",
        _ => false,
    }
}
