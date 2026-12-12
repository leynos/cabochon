//! Single-line extended-grapheme editing with transient host composition.

use unicode_segmentation::UnicodeSegmentation;

/// A host input method owns its preedit until commit or cancellation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ImeEvent {
    /// Start accepting composition events.
    Enabled,
    /// Provisional text with a UTF-8 byte offset relative to its start.
    Preedit(String, usize),
    /// Replace the provisional text with committed input.
    Commit(String),
    /// Cancel composition without changing the model.
    Disabled,
}

/// Input that cannot be represented in a single-line property.
#[derive(Debug, Clone, Copy, Eq, PartialEq, thiserror::Error)]
pub enum EditError {
    /// An edit or a transient preview exceeds the field limit.
    #[error("single-line field exceeds 4096 bytes")]
    Limit,
    /// A control character, line separator or invalid caret was supplied.
    #[error("invalid single-line edit")]
    Invalid,
    /// The application rejected the proposed value.
    #[error("property change refused")]
    Rejected,
}

/// Current text and insertion position. The committed position always falls
/// on an extended grapheme boundary, even when inserting combining characters.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct Field {
    /// Accepted text.
    value: String,
    /// Committed insertion position in bytes.
    caret: usize,
    /// Host composition lifecycle.
    enabled: bool,
    /// Provisional text and UTF-8 cursor.
    preedit: Option<(String, usize)>,
}

/// Validate both provisional and committed values before copying.
fn validate(text: &str, existing: usize) -> Result<(), EditError> {
    if existing.saturating_add(text.len()) > 4096 {
        return Err(EditError::Limit);
    }
    if text.contains(char::is_control) || text.contains(['\u{2028}', '\u{2029}']) {
        return Err(EditError::Invalid);
    }
    Ok(())
}

impl Field {
    /// Place the caret at the end, for example after loading a property.
    ///
    /// # Errors
    ///
    /// Reject multi-line or oversized input.
    pub fn new(value: String) -> Result<Self, EditError> {
        validate(&value, 0)?;
        Ok(Self {
            caret: value.len(),
            value,
            ..Self::default()
        })
    }

    /// Read the committed value, for example to update a model.
    #[must_use]
    pub fn value(&self) -> &str { &self.value }

    /// Text and insertion offset to present, including any provisional text.
    #[must_use]
    pub fn preview(&self) -> (String, usize) {
        let mut text = self.value.clone();
        if let Some((draft, caret)) = &self.preedit {
            text.insert_str(self.caret, draft);
            (text, self.caret + caret)
        } else {
            (text, self.caret)
        }
    }

    /// Move to the nearest boundary before the current cluster.
    fn previous(&self) -> usize {
        self.value
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .take_while(|i| *i < self.caret)
            .last()
            .unwrap_or(0)
    }

    /// Find the first boundary at or after a byte position.
    fn boundary(&self, offset: usize) -> usize {
        self.value
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .find(|i| *i >= offset)
            .unwrap_or(self.value.len())
    }

    /// Insert direct keyboard input, for example a pasted word.
    ///
    /// # Errors
    ///
    /// Preserve text on validation failure.
    pub fn insert(&mut self, text: &str) -> Result<(), EditError> {
        validate(text, self.value.len())?;
        self.value.insert_str(self.caret, text);
        self.caret = self.boundary(self.caret + text.len());
        self.preedit = None;
        Ok(())
    }

    /// Consume editing keys by grapheme. For example Backspace removes a
    /// base letter together with its combining accents.
    pub fn key(&mut self, key: &str) -> bool {
        if self.preedit.is_some() {
            if key == "Escape" {
                self.preedit = None;
            }
            return true;
        }
        match key {
            "Left" => self.caret = self.previous(),
            "Right" => self.caret = self.boundary(self.caret + 1),
            "Home" => self.caret = 0,
            "End" => self.caret = self.value.len(),
            "Backspace" => self.erase(self.previous(), self.caret),
            "Delete" => self.erase(self.caret, self.boundary(self.caret + 1)),
            _ => return false,
        }
        true
    }

    /// Re-segment across the deletion seam, which can join adjacent clusters.
    fn erase(&mut self, start: usize, end: usize) {
        self.value.replace_range(start..end, "");
        self.caret = self.boundary(start);
    }

    /// Apply host composition, for example preedit "ni" followed by commit "你".
    ///
    /// # Errors
    ///
    /// Reject invalid text or cursor positions before changing the preview.
    pub fn ime(&mut self, event: ImeEvent) -> Result<(), EditError> {
        match event {
            ImeEvent::Enabled => self.enabled = true,
            ImeEvent::Disabled => {
                self.enabled = false;
                self.preedit = None;
            }
            _ if !self.enabled => {}
            ImeEvent::Preedit(text, caret) => {
                validate(&text, self.value.len())?;
                if !text.is_char_boundary(caret) {
                    return Err(EditError::Invalid);
                }
                self.preedit = (!text.is_empty()).then_some((text, caret));
            }
            ImeEvent::Commit(text) => self.insert(&text)?,
        }
        Ok(())
    }
}
