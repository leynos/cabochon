//! Bridge field drafts to application properties only on a committed change.

use super::Surface;
use crate::{Application, EditError, Element, Field, Input, Target};

/// A draft belongs to exactly one focus visit.
pub(super) struct Editor {
    /// Originating control.
    pub owner: Element,
    /// Property bound by the resource.
    pub property: String,
    /// Current display state.
    pub field: Field,
}

impl Surface {
    /// Cancel provisional input when focus or the underlying property changes.
    pub(super) fn sync_editor(&mut self, app: &impl Application) -> Result<(), EditError> {
        let focus = self.nav.focus.as_ref().filter(|_| self.focused);
        let binding = focus.and_then(|id| self.nav.targets.get(id));
        let (Some(owner), Some(Target::Field(property))) = (focus, binding) else {
            self.editor = None;
            return Ok(());
        };
        let stored = app
            .inspector(self.id)
            .and_then(|mut values| values.remove(property));
        let Some(value) = stored else {
            self.editor = None;
            return Ok(());
        };
        if self
            .editor
            .as_ref()
            .is_some_and(|current| current.owner == *owner && current.field.value() == value)
        {
            return Ok(());
        }
        self.editor = Some(Editor {
            owner: owner.clone(),
            property: property.clone(),
            field: Field::new(value)?,
        });
        Ok(())
    }

    /// Stage a private candidate so rejected changes preserve the prior caret.
    pub(super) fn edit(
        &mut self,
        input: &Input,
        app: &mut impl Application,
    ) -> Result<bool, EditError> {
        let Some(editor) = &mut self.editor else {
            return Ok(false);
        };
        let mut candidate = editor.field.clone();
        match input {
            Input::Ime(event) => candidate.ime(event.clone())?,
            Input::Text(text) => candidate.insert(text)?,
            Input::Key(key, _) if candidate.key(key) => {}
            _ => return Ok(false),
        }
        if candidate.value() != editor.field.value() {
            app.set_property(self.id, &editor.property, candidate.value())?;
        }
        editor.field = candidate;
        Ok(true)
    }
}
