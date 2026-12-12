//! Resource-defined document, inspector and native command dispatch.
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
    Session,
    ViewContext,
    WindowId,
};
use cabochon_clerestory_hosted::Mode;
use cabochon_escutcheon::{CommandId, LocaleChain, MemorySource, ResourcePath, StringKey, compile};

use crate::{
    DeskError,
    Failure,
    project::{Action, Desk, Fields, Page},
};

/// Resource command keys paired with the application's semantic operations.
const COMMANDS: [(&str, Action); 4] = [
    ("source.create", Action::Create),
    ("source.save", Action::Save),
    ("document.insert", Action::Insert),
    ("document.select", Action::Select),
];

/// Preserve a complete frame while the user edits or a command fails.
pub(crate) struct Window {
    /// Owner of the active project.
    desk: Desk,
    /// Current committed content.
    page: Page,
    /// Editable inspector draft.
    fields: Fields,
    /// Resource validation contract.
    commands: Vec<CommandId>,
    /// Failure shown at the point of use.
    issue: Option<String>,
    /// Monotonic repaint generation.
    generation: u64,
}

impl Window {
    /// Require every routed command at session creation.
    pub fn new(desk: Desk, page: Page, fields: Fields) -> Self {
        let commands = COMMANDS
            .iter()
            .map(|(name, _)| *name)
            .chain(["view.inspector", "app.quit"])
            .map(|s| CommandId(s.into()))
            .collect();
        Self {
            desk,
            page,
            fields,
            commands,
            issue: None,
            generation: 0,
        }
    }

    /// Update the visible snapshot only after publication succeeds.
    pub fn apply(&mut self, action: Action) -> Result<(), DeskError> {
        self.desk.apply(action, &self.fields, &self.page)?;
        self.page = self.desk.page()?;
        if let Some(b) = self.page.balance {
            self.fields.minor = b.amount.0.to_string();
        }
        self.fields.expected = None;
        self.generation = self.generation.saturating_add(1);
        self.issue = None;
        Ok(())
    }

    /// A failed unattended request must not report stale success.
    pub fn report(&self) -> Result<String, Failure> {
        if let Some(message) = &self.issue {
            return Err(message.clone().into());
        }
        Ok(serde_json::to_string(&self.page.inspector)?)
    }
}

impl Application for Window {
    fn commands(&self) -> &[CommandId] { &self.commands }
    fn enabled(&self, id: &CommandId) -> bool { self.commands.contains(id) }
    fn handle_command(&mut self, id: &CommandId, context: &mut CommandContext) -> CommandOutcome {
        if context.responder != Responder::Application {
            return CommandOutcome::Pass;
        }
        match id.0.as_str() {
            "app.quit" => CommandOutcome::Quit,
            "view.inspector" => CommandOutcome::Inspector,
            name => {
                let Some((_, action)) = COMMANDS.iter().find(|(key, _)| *key == name) else {
                    return CommandOutcome::Pass;
                };
                if let Err(e) = self.apply(*action) {
                    self.issue = Some(e.to_string());
                }
                CommandOutcome::Handled
            }
        }
    }
    fn content(&self, _: &ViewContext) -> Option<ContentFrame> {
        Some(ContentFrame {
            scene: self.page.scene.clone()?,
            revision: ContentRevision(self.generation),
        })
    }
    fn label(&self, _: WindowId, key: &StringKey) -> Option<String> {
        if key.0 == "status" {
            self.issue
                .clone()
                .or_else(|| self.page.inspector.amount.clone())
        } else {
            None
        }
    }
    fn inspector(&self, _: WindowId) -> Option<InspectorModel> {
        let info = &self.page.inspector;
        let mut values = InspectorModel::from([
            ("minor".into(), self.fields.minor.clone()),
            ("view".into(), self.fields.view.clone()),
            ("identity".into(), info.source.clone()),
            ("provider".into(), info.provider.clone()),
            ("views".into(), info.views.join(", ")),
            ("access".into(), info.access.into()),
        ]);
        for (key, method) in &info.selectors {
            values.insert((*key).into(), method.clone());
        }
        Some(values)
    }
    fn set_property(&mut self, _: WindowId, key: &str, value: &str) -> Result<(), EditError> {
        match key {
            "minor" => value.clone_into(&mut self.fields.minor),
            "view" => value.clone_into(&mut self.fields.view),
            _ => return Err(EditError::Rejected),
        }
        Ok(())
    }
}

/// Exercise scripted keys through the native event loop or wait for a person.
pub(super) fn run(
    app: Window,
    action: Option<Action>,
    interactive: bool,
) -> Result<String, Failure> {
    let source = MemorySource::new([
        (
            ResourcePath::new("desk.escutcheon.kdl")?,
            include_str!("../resources/desk.escutcheon.kdl").into(),
        ),
        (
            ResourcePath::new("locales/en-GB/desk.ftl")?,
            include_str!("../resources/locales/en-GB/desk.ftl").into(),
        ),
    ]);
    let bundle = compile(&source, &LocaleChain::new(&["en-GB"])?)?;
    let layout = Arc::new(ParleyTextLayout::new(vec![cabochon_fonts::LATIN.into()])?);
    let mut session = Session::new(app, bundle, layout)?;
    let mode = match action {
        None if interactive => Mode::Interactive,
        None => Mode::FirstFrame,
        Some(command) => {
            let key = match command {
                Action::Create => "Ctrl+N",
                Action::Insert => "Ctrl+E",
                Action::Save => "Ctrl+S",
                Action::Select => "Ctrl+G",
            };
            Mode::Replay(vec![Input::Key(key.into(), None)])
        }
    };
    let report = cabochon_clerestory_hosted::run(&mut session, "desk", mode)?;
    if let Some(expected) = action {
        check_delivery(expected, &report.commands)?;
    }
    session.application().report()
}

/// A stale shortcut mapping must not masquerade as the requested edit.
pub(crate) fn check_delivery(
    expected: Action,
    log: &[cabochon_clerestory::shell::Dispatch],
) -> Result<(), Failure> {
    let delivered = log.iter().any(|entry| {
        entry.outcome == CommandOutcome::Handled
            && COMMANDS.contains(&(entry.command.0.as_str(), expected))
    });
    if !delivered {
        return Err("requested command was not delivered".into());
    }
    Ok(())
}
