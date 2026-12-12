//! Canonical, layout-independent command chords shared by parser and host.

use std::{collections::BTreeSet, fmt};

/// Ordered modifiers have one spelling in menus and conflict diagnostics.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Modifier {
    /// Control key.
    Ctrl,
    /// Alternate key.
    Alt,
    /// Shift key.
    Shift,
    /// Platform meta key.
    Meta,
}

/// One key with an unordered set of distinct modifiers.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Shortcut {
    /// Canonical display order.
    modifiers: BTreeSet<Modifier>,
    /// Logical key name.
    key: String,
}

/// Malformed shortcut, e.g. a modifier repeated twice.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("invalid command shortcut")]
pub struct ShortcutError;

impl Shortcut {
    /// Parse one accelerator, e.g. `shift+ctrl+q` displays as `Ctrl+Shift+Q`.
    ///
    /// # Errors
    ///
    /// Reject repeated or unknown modifiers and unsupported keys.
    pub fn parse(value: &str) -> Result<Self, ShortcutError> {
        let mut parts = value.split('+').map(str::trim);
        let key = canonical(parts.next_back().ok_or(ShortcutError)?)?;
        let mut modifiers = BTreeSet::new();
        for token in parts {
            let modifier = match token.to_ascii_lowercase().as_str() {
                "control" | "ctrl" => Modifier::Ctrl,
                "alt" => Modifier::Alt,
                "shift" => Modifier::Shift,
                "meta" => Modifier::Meta,
                _ => return Err(ShortcutError),
            };
            if !modifiers.insert(modifier) {
                return Err(ShortcutError);
            }
        }
        Ok(Self { modifiers, key })
    }

    /// Match a logical chord with an optional Latin-layout fallback.
    /// For example, `Ctrl+Й` can supply `Ctrl+Q` from the same key event.
    #[must_use]
    pub fn matches(&self, logical: &str, latin: Option<&str>) -> bool {
        std::iter::once(logical)
            .chain(latin)
            .any(|s| Self::parse(s).as_ref() == Ok(self))
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for modifier in &self.modifiers {
            write!(f, "{modifier:?}+")?;
        }
        f.write_str(&self.key)
    }
}

/// Normalize function keys, single printable keys and named editing keys.
fn canonical(value: &str) -> Result<String, ShortcutError> {
    if value.len() == 1 && value.bytes().all(|b| b.is_ascii_graphic()) {
        return Ok(value.to_ascii_uppercase());
    }
    let upper = value.to_ascii_uppercase();
    if let Some(n) = upper
        .strip_prefix('F')
        .and_then(|d| d.parse::<u8>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        return Ok(format!("F{n}"));
    }
    [
        "Space",
        "Enter",
        "Escape",
        "Backspace",
        "Delete",
        "Tab",
        "Left",
        "Right",
        "Up",
        "Down",
        "Plus",
    ]
    .into_iter()
    .find(|key| key.eq_ignore_ascii_case(value))
    .map(str::to_owned)
    .ok_or(ShortcutError)
}
