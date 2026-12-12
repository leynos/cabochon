//! A substrate-only application. It depends on declared commands and labels.

use std::sync::Arc;

use cabochon_burin::ParleyTextLayout;
use cabochon_clerestory::{
    Application,
    CommandContext,
    CommandOutcome,
    ContentFrame,
    EditError,
    InspectorModel,
    Responder,
    ViewContext,
    WindowId,
};
use cabochon_escutcheon::{
    CommandId,
    Localizer,
    MessageArgs,
    ResourceBundle,
    StandardDialogKind,
    StringKey,
};
use camino::Utf8PathBuf;

use crate::{Error, export};

/// Bound application state. Commands operate on the last presented document.
pub(crate) struct Hello {
    /// Required application actions.
    required: Vec<CommandId>,
    /// Shared face collection.
    layout: Arc<ParleyTextLayout>,
    /// Explicit publication authority.
    destination: Option<Utf8PathBuf>,
    /// Inspector value.
    greeting: String,
    /// Dynamic status message.
    status: Option<String>,
    /// Localized success messages.
    published: String,
    /// Prepared a print job.
    printed: String,
    /// Application command failed, also reported through the shell.
    pub failed: bool,
}

impl Hello {
    /// Initialize the editor and localized status messages from the bundle.
    pub fn new(
        bundle: &ResourceBundle,
        layout: Arc<ParleyTextLayout>,
        destination: Option<Utf8PathBuf>,
    ) -> Result<Self, Error> {
        let required = [
            "app.quit",
            "app.about",
            "content.export",
            "content.print",
            "view.inspector",
            "view.palette",
            "app.diagnostics",
            "view.zoom",
            "view.appearance",
        ]
        .into_iter()
        .map(|s| CommandId(s.into()))
        .collect();
        let message = |name: &str| {
            bundle
                .lookup(&StringKey(name.into()), &MessageArgs::new())
                .map(|v| v.text)
        };
        Ok(Self {
            required,
            layout,
            destination,
            greeting: String::new(),
            status: None,
            published: message("published")?,
            printed: message("printed")?,
            failed: false,
        })
    }

    /// Generate a print preview ticket or publish to a caller-selected directory.
    fn produce(
        &mut self,
        context: &CommandContext,
        printing: bool,
    ) -> Result<CommandOutcome, Error> {
        let page = context.document.as_deref().ok_or("no document")?;
        if printing {
            export::print(&page.scene, self.layout.as_ref())?;
            self.status = Some(self.printed.clone());
            return Ok(CommandOutcome::Panel("print"));
        }
        let Some(path) = &self.destination else {
            return Ok(CommandOutcome::Dialog(StandardDialogKind::Alert));
        };
        export::export(page, self.layout.as_ref(), path, false)?;
        self.status = Some(self.published.clone());
        Ok(CommandOutcome::Handled)
    }
}

impl Application for Hello {
    fn commands(&self) -> &[CommandId] { &self.required }
    fn enabled(&self, id: &CommandId) -> bool { self.required.contains(id) }
    fn handle_command(&mut self, id: &CommandId, context: &mut CommandContext) -> CommandOutcome {
        if context.responder != Responder::Application {
            return CommandOutcome::Pass;
        }
        match id.0.as_str() {
            "app.quit" => CommandOutcome::Quit,
            "app.about" => CommandOutcome::Dialog(StandardDialogKind::About),
            "view.inspector" => CommandOutcome::Inspector,
            "content.print" | "content.export" => self
                .produce(context, id.0 == "content.print")
                .unwrap_or_else(|_| {
                    self.failed = true;
                    CommandOutcome::Panel("output-error")
                }),
            "view.palette" => CommandOutcome::Panel("palette"),
            "app.diagnostics" => CommandOutcome::Panel("diagnostics"),
            "view.zoom" => CommandOutcome::Panel("zoom"),
            "view.appearance" => CommandOutcome::Panel("appearance"),
            _ => CommandOutcome::Pass,
        }
    }
    fn content(&self, _: &ViewContext) -> Option<ContentFrame> { None }
    fn label(&self, _: WindowId, key: &StringKey) -> Option<String> {
        match key.0.as_str() {
            "greeting" if !self.greeting.is_empty() => Some(self.greeting.clone()),
            "status" => self.status.clone(),
            _ => None,
        }
    }
    fn inspector(&self, _: WindowId) -> Option<InspectorModel> {
        Some(InspectorModel::from([(
            "greeting".into(),
            self.greeting.clone(),
        )]))
    }
    fn set_property(&mut self, _: WindowId, key: &str, value: &str) -> Result<(), EditError> {
        if key != "greeting" {
            return Err(EditError::Rejected);
        }
        value.clone_into(&mut self.greeting);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Verify that undeclared edits cannot silently change the document.
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn reject_unknown_property() -> Result<(), Error> {
        let bundle = crate::resources::load("en-GB", None)?;
        let mut app = Hello::new(
            &bundle,
            crate::fonts::layout(crate::cli::Fonts::Bundled)?,
            None,
        )?;
        let id = WindowId(1);
        let before = app.inspector(id);
        pretty_assertions::assert_eq!(
            app.set_property(id, "other", "change"),
            Err(EditError::Rejected),
            "unknown property"
        );
        pretty_assertions::assert_eq!(app.inspector(id), before, "editor changed");
        Ok(())
    }
}
