//! Small command application exercised through real resource and shell ports.

use std::sync::Arc;

use cabochon_clerestory::{
    shell::{HostWindowId, WakeToken, headless::HeadlessShell},
    *,
};
use cabochon_escutcheon::{
    CommandId,
    DirectorySource,
    LocaleChain,
    ResourceBundle,
    StandardDialogKind,
    compile,
};
use cabochon_substrate_testkit::MonospaceTextLayout;

pub type Error = Box<dyn std::error::Error>;

/// Compile the same directory as the resource checker.
pub fn resources() -> Result<ResourceBundle, Error> {
    Ok(compile(
        &DirectorySource::open("../cabochon-escutcheon/tests/fixtures/hello-window")?,
        &LocaleChain::new(&[])?,
    )?)
}

#[derive(Default)]
pub struct App {
    /// Optional editable property.
    pub greeting: Option<String>,
    /// Required command declarations.
    pub required: Vec<CommandId>,
    /// Observed responder order.
    pub offers: Vec<Responder>,
    /// Responders accepting export.
    pub accept: Vec<Responder>,
    /// Wake delivery.
    pub token: Option<WakeToken>,
    /// Optional document.
    pub frame: Option<ContentFrame>,
    /// Optional damage requests.
    pub invalidate: usize,
    /// Refuse closure while dirty.
    pub veto: bool,
}

impl Application for App {
    fn commands(&self) -> &[CommandId] { &self.required }
    fn enabled(&self, id: &CommandId) -> bool { id.0 != "content.print" }
    fn handle_command(&mut self, id: &CommandId, context: &mut CommandContext) -> CommandOutcome {
        self.offers.push(context.responder.clone());
        if self.accept.contains(&context.responder) {
            return CommandOutcome::Handled;
        }
        if context.responder != Responder::Application {
            return CommandOutcome::Pass;
        }
        if let Some(frame) = &self.frame {
            for _ in 0..self.invalidate {
                context.invalidate(frame.scene.page.media);
            }
        }
        match id.0.as_str() {
            "app.about" => CommandOutcome::Dialog(StandardDialogKind::About),
            "app.quit" => CommandOutcome::Quit,
            "view.inspector" => CommandOutcome::Inspector,
            "window.close" if self.veto => CommandOutcome::Veto,
            "content.export" => CommandOutcome::Handled,
            _ => CommandOutcome::Pass,
        }
    }
    fn content(&self, _: &ViewContext) -> Option<ContentFrame> { self.frame.clone() }
    fn inspector(&self, _: WindowId) -> Option<InspectorModel> {
        Some(InspectorModel::from([(
            "greeting".into(),
            self.greeting.clone()?,
        )]))
    }
    fn label(&self, _: WindowId, key: &cabochon_escutcheon::StringKey) -> Option<String> {
        self.greeting
            .clone()
            .filter(|s| key.0 == "greeting" && !s.is_empty())
    }
    fn set_property(&mut self, _: WindowId, key: &str, value: &str) -> Result<(), EditError> {
        if key != "greeting" || value == "forbidden" {
            return Err(EditError::Rejected);
        }
        self.greeting = Some(value.to_owned());
        Ok(())
    }
    fn woken(&mut self, token: WakeToken) { self.token = Some(token); }
}

/// An open window with command recording.
pub struct Rig {
    /// Session under test.
    pub session: Session<App>,
    /// Reference adapter.
    pub shell: HeadlessShell,
    /// Initial window.
    pub id: HostWindowId,
}

impl Rig {
    /// Start with one declaration-backed window.
    pub fn new(app: App) -> Result<Self, Error> {
        let mut session = Session::new(app, resources()?, Arc::new(MonospaceTextLayout))?;
        let mut shell = HeadlessShell::default();
        let id = session.open("hello", WindowId(1), &mut shell)?;
        Ok(Self { session, shell, id })
    }
    /// Send one host event.
    pub fn send(&mut self, input: Input) -> Result<SessionStatus, SessionError> {
        self.session
            .handle(HostEvent::Window(self.id, input), &mut self.shell)
    }
    /// Press a logical chord.
    pub fn key(&mut self, chord: &str) -> Result<SessionStatus, SessionError> {
        self.send(Input::Key(chord.into(), None))
    }
}
