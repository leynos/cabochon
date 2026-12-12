//! A native document or focused editor backed by the same project commands.
use std::sync::Arc;

use cabochon_burin::ParleyTextLayout;
use cabochon_clerestory::{
    Application,
    CommandContext,
    CommandOutcome,
    ContentFrame,
    ContentRevision,
    EditError,
    Input,
    InspectorModel,
    Responder,
    ViewContext,
    WindowId,
};
use cabochon_clerestory_hosted::Mode;
use cabochon_escutcheon::{CommandId, LocaleChain, MemorySource, ResourcePath, StringKey, compile};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Error, Request, Result, Session, page};

/// The initial read never publishes. An unattended edit requires explicit replay.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Open {
    /// A show or focus request.
    read: Request,
    /// Single edit buffer to display or submit.
    draft: Option<String>,
    /// Request one undo instead of a save.
    #[serde(default)]
    undo: bool,
}

/// Preserve the committed page and uncommitted input separately.
struct Editor {
    /// Own the project lock until all desktop activity finishes.
    project: Session,
    /// Provider exclusions must survive a note save or undo.
    disabled: Vec<String>,
    /// Current serialized inspection.
    report: Value,
    /// Committed scene for redraw.
    frame: ContentFrame,
    /// Commands declared by the application.
    actions: Vec<CommandId>,
    /// Inspector field, including invalid intermediate values.
    draft: String,
    /// Failure presented in the status band.
    error: Option<Error>,
}

/// Offer direct text for notes and diagram source, structured edits elsewhere.
fn buffer(report: &Value) -> String {
    report
        .pointer("/note/text")
        .or_else(|| report.get("source"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The single-line inspector uses JSON escapes inside textual drafts.
fn encode(report: &Value, value: &str) -> String {
    if report.get("note").is_some()
        || report.get("editor").and_then(Value::as_str) == Some("cabochon.diagram")
    {
        let quoted = json!(value).to_string();
        return quoted
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(value)
            .to_owned();
    }
    value.to_owned()
}

/// Defer validation until save so partial escapes remain editable.
fn decode(value: &str) -> Result<String> {
    serde_json::from_str(&format!(r#""{value}""#)).map_err(|_| Error::Invalid)
}

impl Editor {
    /// Construct one command from a visible, revision-bound selection.
    fn request(&self, undo: bool) -> Result<Request> {
        let target = &self.report;
        let editor = target.get("editor").and_then(Value::as_str);
        let change = match (undo, editor) {
            (true, _) => json!({"kind":"undo"}),
            (false, None) => json!({"kind":"text","text":decode(&self.draft)?}),
            (false, Some("cabochon.diagram")) => json!(decode(&self.draft)?),
            (false, Some(_)) => serde_json::from_str(&self.draft).map_err(|_| Error::Invalid)?,
        };
        let mut request = json!({"op":"edit","id":target.get("id"),"expected":target.get("revision"),"change":change});
        if let Some(name) = editor {
            let fields = request.as_object_mut().ok_or(Error::Invalid)?;
            fields.insert("op".into(), json!("focus"));
            fields.insert("editor".into(), json!(name));
        }
        serde_json::from_value(request).map_err(|_| Error::Invalid)
    }

    /// Keep the new revision even when subsequent presentation fails.
    fn apply(&mut self, undo: bool) -> Result<()> {
        let request = self.request(undo)?;
        let updated = self.project.execute(request)?;
        self.report = if self.disabled.is_empty() {
            updated
        } else {
            let id = serde_json::from_value(updated.get("id").ok_or(Error::Invalid)?.clone())
                .map_err(|_| Error::Invalid)?;
            let snapshot = self.project.store.snapshot()?;
            crate::notes::show(&snapshot, id, &self.disabled)?
        };
        self.draft = encode(&self.report, &buffer(&self.report));
        self.frame.scene = Arc::new(page::scene(&self.report)?);
        self.frame.revision.0 = self.frame.revision.0.saturating_add(1);
        Ok(())
    }
}
impl Application for Editor {
    fn commands(&self) -> &[CommandId] { &self.actions }
    fn enabled(&self, id: &CommandId) -> bool { self.actions.contains(id) }
    fn handle_command(&mut self, id: &CommandId, context: &mut CommandContext) -> CommandOutcome {
        if context.responder != Responder::Application {
            return CommandOutcome::Pass;
        }
        match id.0.as_str() {
            "app.quit" => CommandOutcome::Quit,
            "view.inspector" => CommandOutcome::Inspector,
            "edit.save" | "edit.undo" => {
                self.error = self.apply(id.0 == "edit.undo").err();
                CommandOutcome::Handled
            }
            _ => CommandOutcome::Pass,
        }
    }
    fn content(&self, _: &ViewContext) -> Option<ContentFrame> { Some(self.frame.clone()) }
    fn inspector(&self, _: WindowId) -> Option<InspectorModel> {
        Some(InspectorModel::from([
            ("draft".into(), self.draft.clone()),
            ("source".into(), self.report.get("id")?.as_str()?.into()),
        ]))
    }
    fn set_property(
        &mut self,
        _: WindowId,
        key: &str,
        value: &str,
    ) -> std::result::Result<(), EditError> {
        if key != "draft" || value.len() > 65536 {
            return Err(EditError::Rejected);
        }
        value.clone_into(&mut self.draft);
        Ok(())
    }
    fn label(&self, _: WindowId, key: &StringKey) -> Option<String> {
        if key.0 == "status" {
            self.error.as_ref().map(ToString::to_string)
        } else {
            None
        }
    }
}

/// Load the trusted resource bundle once per native session.
fn bundle() -> Result<cabochon_escutcheon::ResourceBundle> {
    let source = MemorySource::new([
        (
            ResourcePath::new("main.escutcheon.kdl").map_err(|_| Error::Presentation)?,
            include_str!("../resources/main.escutcheon.kdl").into(),
        ),
        (
            ResourcePath::new("locales/en-GB/main.ftl").map_err(|_| Error::Presentation)?,
            include_str!("../resources/locales/en-GB/main.ftl").into(),
        ),
    ]);
    compile(
        &source,
        &LocaleChain::new(&["en-GB"]).map_err(|_| Error::Presentation)?,
    )
    .map_err(|_| Error::Presentation)
}

/// Replay goes through the same resource commands as physical keyboard input.
pub(super) fn run(mut project: Session, open: Open, interactive: bool) -> Result<Value> {
    let disabled = match &open.read {
        Request::Show { disabled, .. } => disabled.clone(),
        _ => Vec::new(),
    };
    project.writable = false;
    let report = project.execute(open.read)?;
    if report.get("id").is_none() {
        return Err(Error::Invalid);
    }
    project.writable = true;
    let mode = match (interactive, open.undo, open.draft.is_some()) {
        (true, ..) => Mode::Interactive,
        (_, true, _) => Mode::Replay(vec![Input::Key("Ctrl+Z".into(), None)]),
        (_, _, true) => Mode::Replay(vec![Input::Key("Ctrl+S".into(), None)]),
        _ => Mode::FirstFrame,
    };
    let frame = ContentFrame {
        scene: Arc::new(page::scene(&report)?),
        revision: ContentRevision(0),
    };
    let draft = encode(&report, &open.draft.unwrap_or_else(|| buffer(&report)));
    let actions = ["edit.save", "edit.undo", "view.inspector", "app.quit"]
        .map(|id| CommandId(id.into()))
        .to_vec();
    let app = Editor {
        disabled,
        project,
        report,
        frame,
        actions,
        draft,
        error: None,
    };
    let layout = Arc::new(
        ParleyTextLayout::new(vec![cabochon_fonts::LATIN.into()])
            .map_err(|_| Error::Presentation)?,
    );
    let mut session = cabochon_clerestory::Session::new(app, bundle()?, layout)
        .map_err(|_| Error::Presentation)?;
    let replay = matches!(mode, Mode::Replay(_));
    let delivery = cabochon_clerestory_hosted::run(&mut session, "workspace", mode)
        .map_err(|_| Error::Presentation)?;
    let result = session.application();
    let missed = replay && delivery.commands.is_empty();
    if result.error.is_some() || missed {
        return Err(Error::Invalid);
    }
    Ok(result.report.clone())
}

#[cfg(test)]
mod tests {
    //! Single-line input must not corrupt source before the user saves.
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn escaped() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let store = cabochon_store::LocalStore::open(directory.path().to_str().ok_or("path")?)?;
        let mut project = Session {
            store,
            writable: true,
        };
        let text = "literal \\n and\nnewline";
        let report = project.execute(Request::Create {
            title: "Source".into(),
            folder: String::new(),
            text: text.into(),
        })?;
        let frame = ContentFrame {
            scene: Arc::new(page::scene(&report)?),
            revision: ContentRevision(0),
        };
        let mut editor = Editor {
            disabled: vec![],
            project,
            report,
            frame,
            actions: vec![],
            draft: String::new(),
            error: None,
        };
        let id = WindowId(1);
        assert_eq!(
            editor.set_property(id, "source", "other"),
            Err(EditError::Rejected),
            "identity changed"
        );
        editor
            .set_property(id, "draft", &encode(&editor.report, text))
            .map_err(|_| "edit")?;
        editor.apply(false)?;
        assert_eq!(
            editor.report.pointer("/note/text"),
            Some(&json!(text)),
            "newline conversion"
        );
        Ok(())
    }
}
