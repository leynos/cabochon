//! Locale negotiation and pseudo-localization operate on Fluent text elements.

use std::collections::BTreeMap;

use cabochon_lapidary::scene::TextDirection;
use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

use crate::{Diagnostic, DiagnosticCode, ResourcePath, ResourceSource, StringKey};

/// Fallback terminates here even for a pseudo-locale.
const BASE: &str = "en-GB";

/// Preferred locales in host order, with the mandatory base last.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LocaleChain(Vec<String>);

/// Failures to select or format a message.
#[derive(Debug, Clone, Copy, Eq, PartialEq, thiserror::Error)]
pub enum LookupError {
    /// Locale tag cannot be parsed.
    #[error("invalid locale")]
    Locale,
    /// No candidate contains this message.
    #[error("missing message")]
    Missing,
    /// Missing arguments and cyclic references are author errors.
    #[error("message formatting failed")]
    Format,
}

impl LocaleChain {
    /// Select preferred languages, e.g. `LocaleChain::new(&["fr-CA","fr"])`.
    ///
    /// # Errors
    ///
    /// Reject more than sixteen preferences or malformed tags.
    pub fn new(tags: &[&str]) -> Result<Self, LookupError> {
        if tags.len() > 16 {
            return Err(LookupError::Locale);
        }
        let mut chain = Vec::new();
        for tag in tags {
            let canonical = language(tag)?.to_string();
            if canonical == BASE {
                break;
            }
            if !chain.contains(&canonical) {
                chain.push(canonical);
            }
        }
        chain.push(BASE.to_owned());
        Ok(Self(chain))
    }
}

/// Parse only through the Unicode locale implementation.
fn language(tag: &str) -> Result<LanguageIdentifier, LookupError> {
    tag.parse().map_err(|_| LookupError::Locale)
}

/// String variables, keyed without Fluent's dollar prefix.
pub type MessageArgs = BTreeMap<String, String>;

/// Rendered text and the locale that supplied it.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LocalizedText {
    /// Formatted content with bidirectional isolation.
    pub text: String,
    /// Canonical locale tag.
    pub locale: String,
    /// True if the first preference did not supply this message.
    pub fallback: bool,
}

/// A shell needs only lookup and base writing direction.
pub trait Localizer {
    /// Resolve a label such as `file` through the configured chain.
    ///
    /// # Errors
    ///
    /// Missing keys and invalid substitutions remain distinct.
    fn lookup(&self, key: &StringKey, args: &MessageArgs) -> Result<LocalizedText, LookupError>;
    /// Report paragraph direction, e.g. right to left for `ar-XB`.
    fn direction(&self) -> TextDirection;
}

/// Each language owns a separate Fluent resolution context.
type Messages = FluentBundle<FluentResource>;

/// Retain a parsed base even when a preferred translation is available.
pub(crate) struct Catalogue {
    /// Requested order.
    chain: LocaleChain,
    /// All installed locales.
    tables: BTreeMap<String, Messages>,
}

impl Catalogue {
    /// Validate each translation independently, with a separate pseudo copy.
    pub(crate) fn load(
        source: &dyn ResourceSource,
        app: &str,
        chain: &LocaleChain,
    ) -> Result<Self, Diagnostic> {
        let dir =
            ResourcePath::new("locales").map_err(|_| Diagnostic::root("invalid locale path"))?;
        let mut paths = source.list(&dir).map_err(|_| Diagnostic::source(&dir))?;
        paths.sort();
        if paths.len() > 32 {
            return Err(Diagnostic::source(&dir));
        }
        let mut tables = BTreeMap::new();
        for folder in paths {
            let (tag, file, text) = read_locale(source, &folder, app)?;
            for alias in chain.0.iter().filter(|s| tag == BASE && pseudo(s)) {
                tables.insert(alias.clone(), bundle(&file, &text, alias)?);
            }
            tables.insert(tag.clone(), bundle(&file, &text, &tag)?);
        }
        if !tables.contains_key(BASE) {
            return Err(Diagnostic::at_start(
                &dir,
                DiagnosticCode::Locale,
                "missing en-GB",
            ));
        }
        Ok(Self {
            chain: chain.clone(),
            tables,
        })
    }

    /// Installed translations, excluding synthesized locales.
    pub(crate) fn count(&self) -> usize { self.tables.keys().filter(|key| !pseudo(key)).count() }

    /// Check base completeness without formatting variable-bearing messages.
    pub(crate) fn contains(&self, key: &StringKey) -> bool {
        self.tables
            .get(BASE)
            .and_then(|b| b.get_message(&key.0))
            .is_some_and(|m| m.value().is_some())
    }
}

/// Generated locales always transform base messages.
fn pseudo(tag: &str) -> bool { matches!(tag, "en-XA" | "ar-XB") }

/// Transform literal fragments before substituting variables.
fn bundle(file: &ResourcePath, text: &str, tag: &str) -> Result<Messages, Diagnostic> {
    let issue = || Diagnostic::at_start(file, DiagnosticCode::Locale, "invalid translation");
    let lang = language(if pseudo(tag) { BASE } else { tag }).map_err(|_| issue())?;
    let mut table = FluentBundle::new(vec![lang]);
    table.set_transform(match tag {
        "en-XA" => Some(|s| fluent_pseudo::transform(s, false, true)),
        "ar-XB" => Some(|s| fluent_pseudo::transform(s, true, false)),
        _ => None,
    });
    let resource = FluentResource::try_new(text.to_owned()).map_err(|(_, errors)| {
        let offset = errors.first().map_or(0, |e| e.pos.start);
        Diagnostic::located(
            file,
            (text, offset),
            DiagnosticCode::Locale,
            "invalid translation",
        )
    })?;
    table.add_resource(resource).map_err(|_| issue())?;
    Ok(table)
}

impl Localizer for Catalogue {
    fn lookup(&self, key: &StringKey, args: &MessageArgs) -> Result<LocalizedText, LookupError> {
        let mut vars = FluentArgs::new();
        for (name, value) in args {
            vars.set(name.as_str(), value.as_str());
        }
        for (index, tag) in self.chain.0.iter().enumerate() {
            let Some(table) = self.tables.get(tag) else {
                continue;
            };
            let Some(message) = table.get_message(&key.0) else {
                continue;
            };
            let pattern = message.value().ok_or(LookupError::Format)?;
            let mut errors = vec![];
            let text = table
                .format_pattern(pattern, Some(&vars), &mut errors)
                .into_owned();
            if !errors.is_empty() {
                return Err(LookupError::Format);
            }
            return Ok(LocalizedText {
                text,
                locale: tag.clone(),
                fallback: index != 0,
            });
        }
        Err(LookupError::Missing)
    }

    fn direction(&self) -> TextDirection {
        match self.chain.0.first().and_then(|tag| tag.split('-').next()) {
            Some("ar" | "he" | "fa" | "ur") => TextDirection::Rtl,
            _ => TextDirection::Ltr,
        }
    }
}

/// Load a canonical locale directory without accepting pseudo-locale overrides.
fn read_locale(
    source: &dyn ResourceSource,
    folder: &ResourcePath,
    app: &str,
) -> Result<(String, ResourcePath, String), Diagnostic> {
    let raw = folder
        .as_str()
        .strip_prefix("locales/")
        .ok_or_else(|| Diagnostic::source(folder))?;
    let tag = language(raw)
        .map_err(|_| Diagnostic::source(folder))?
        .to_string();
    if raw != tag || pseudo(&tag) {
        return Err(Diagnostic::source(folder));
    }
    let file = ResourcePath::new(&format!("{}/{app}.ftl", folder.as_str()))
        .map_err(|_| Diagnostic::source(folder))?;
    let text = source.read(&file).map_err(|_| Diagnostic::source(&file))?;
    Ok((tag, file, text))
}
