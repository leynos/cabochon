//! Compile application resources into toolkit-independent declarations.

mod source;
pub use source::{DirectorySource, MemorySource, ResourcePath, ResourceReadError, ResourceSource};
mod shortcut;
pub use shortcut::{Shortcut, ShortcutError};

mod model;
pub use model::*;

mod diagnostic;
pub use diagnostic::{CompileDiagnostics, Diagnostic, DiagnosticCode, SourceSpan};
mod parse;
pub use parse::parse_manifest;

mod icon;
mod l10n;
mod observe;
use std::collections::BTreeMap;

pub use icon::Icon;
pub use l10n::{LocaleChain, LocalizedText, Localizer, LookupError, MessageArgs};
pub use observe::describe_compile_metrics;

/// A complete application unit. No action is executed during compilation.
pub struct ResourceBundle {
    /// Ordered commands and furniture.
    pub declarations: Declarations,
    /// Verified paths keyed by declaration.
    pub icons: BTreeMap<IconId, Icon>,
    /// Translation contexts with one immutable fallback policy.
    catalogue: l10n::Catalogue,
}

impl ResourceBundle {
    /// Count installed languages, e.g. one for an English-only bundle.
    #[must_use]
    pub fn locale_count(&self) -> usize { self.catalogue.count() }
}

impl Localizer for ResourceBundle {
    fn lookup(&self, key: &StringKey, args: &MessageArgs) -> Result<LocalizedText, LookupError> {
        self.catalogue.lookup(key, args)
    }
    fn direction(&self) -> cabochon_lapidary::scene::TextDirection { self.catalogue.direction() }
}

/// Compile a resource directory or embedded bundle for the selected locales.
///
/// # Errors
///
/// Return located structural, icon and message diagnostics.
///
/// # Examples
///
/// ```
/// use cabochon_escutcheon::{LocaleChain, MemorySource, compile};
/// let preferences = LocaleChain::new(&["fr"])?;
/// assert!(
///     compile(&MemorySource::default(), &preferences).is_err(),
///     "missing manifest"
/// );
/// # Ok::<(),cabochon_escutcheon::LookupError>(())
/// ```
pub fn compile(
    source: &dyn ResourceSource,
    locales: &LocaleChain,
) -> Result<ResourceBundle, CompileDiagnostics> {
    observe::compilation(|| load(source, locales))
}

/// Resolve the manifest before touching referenced assets.
fn load(
    source: &dyn ResourceSource,
    locales: &LocaleChain,
) -> Result<ResourceBundle, CompileDiagnostics> {
    let root = ResourcePath::default();
    let listing = source.list(&root).map_err(|_| Diagnostic::source(&root))?;
    let mut manifests = listing.iter().filter_map(|p| {
        p.as_str()
            .strip_suffix(".escutcheon.kdl")
            .map(|name| (name, p))
    });
    let (app, file) = manifests
        .next()
        .ok_or_else(|| Diagnostic::root("missing manifest"))?;
    if app.is_empty() || manifests.next().is_some() {
        return Err(Diagnostic::root("expected one named manifest").into());
    }
    let text = source.read(file).map_err(|_| Diagnostic::source(file))?;
    let declarations = parse_manifest(file, &text)?;
    let catalogue = l10n::Catalogue::load(source, app, locales)?;
    let mut issues = Vec::new();
    for (key, span) in &declarations.messages {
        if !catalogue.contains(key) {
            issues.push(Diagnostic {
                file: file.clone(),
                span: *span,
                code: DiagnosticCode::Reference,
                message: format!("missing base message {}", key.0),
            });
        }
    }
    let icons = icons(source, &declarations, &mut issues);
    if !issues.is_empty() {
        issues.sort();
        issues.truncate(128);
        return Err(CompileDiagnostics(issues));
    }
    Ok(ResourceBundle {
        declarations,
        icons,
        catalogue,
    })
}

/// Bound compilation even when the same SVG is referenced repeatedly.
fn icons(
    source: &dyn ResourceSource,
    model: &Declarations,
    issues: &mut Vec<Diagnostic>,
) -> BTreeMap<IconId, Icon> {
    let mut output = BTreeMap::new();
    if model.icons.len() > 64 {
        issues.push(Diagnostic::root("too many icons"));
        return output;
    }
    for (id, path) in &model.icons {
        let data = source.read(path).map_err(|_| Diagnostic::source(path));
        match data.and_then(|svg| icon::compile(path, &svg)) {
            Ok(icon) => {
                output.insert(id.clone(), icon);
            }
            Err(error) => issues.push(error),
        }
    }
    output
}
