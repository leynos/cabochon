//! Offer a small resource-defined calculation only on a compatible selection.
use std::{cell::RefCell, sync::Arc};

use cabochon_clerestory::{
    Application,
    CommandContext,
    CommandOutcome,
    ContentFrame,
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
use cabochon_store::LocalStore;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    Error,
    Result,
    formula::{self, Command, Consent, Definition, Host},
};

/// The selected host controls context, never consent.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Open {
    /// Surface where the user selected an address.
    host: Host,
    /// Selection and editable expression.
    formula: Definition,
}

/// A single panel may publish one relationship.
struct Panel {
    /// Exclusive coordinator, also used by direct commands.
    store: LocalStore,
    /// Stable preview inputs. Insertion takes a new snapshot and fresh grants.
    project: Arc<cabochon_store::Project>,
    /// Locally approved operations.
    consent: Consent,
    /// Selected addresses and field buffer.
    definition: Definition,
    /// Names of the declared methods.
    caption: String,
    /// Latest command result for direct comparison.
    result: RefCell<Option<Result<Value>>>,
    /// Resource contract.
    commands: [CommandId; 2],
}

impl Panel {
    /// Re-evaluate the current expression through the broker on submission.
    fn calculate(&mut self) {
        let command = Command::Create {
            formula: self.definition.clone(),
        };
        let outcome = formula::run(&mut self.store, &self.consent, command);
        *self.result.get_mut() = Some(outcome);
    }

    /// Keep failures free of numeric output.
    fn status(&self) -> Option<String> {
        let outcome = self.result.borrow();
        let Ok(result) = outcome.as_ref()? else {
            return Some("failed".into());
        };
        let state = result.get("state")?.as_str()?;
        if let Some(value) = result.get("value") {
            return Some(format!(
                "{value} {} · {state}",
                result.get("unit")?.as_str()?
            ));
        }
        Some(state.into())
    }
}

impl Application for Panel {
    fn commands(&self) -> &[CommandId] { &self.commands }
    fn enabled(&self, id: &CommandId) -> bool {
        id.0 == "app.quit"
            || self
                .result
                .borrow()
                .as_ref()
                .is_none_or(|r| r.as_ref().is_ok_and(|v| v.get("id").is_none()))
    }
    fn handle_command(&mut self, id: &CommandId, context: &mut CommandContext) -> CommandOutcome {
        if context.responder != Responder::Application {
            return CommandOutcome::Pass;
        }
        if id.0 == "app.quit" {
            return CommandOutcome::Quit;
        }
        self.calculate();
        CommandOutcome::Handled
    }
    fn label(&self, _: WindowId, key: &StringKey) -> Option<String> {
        match key.0.as_str() {
            "selection" => Some(self.caption.clone()),
            "result" => self
                .status()
                .or_else(|| self.definition.preview(&self.project, &self.consent).ok()),
            _ => None,
        }
    }
    fn content(&self, _: &ViewContext) -> Option<ContentFrame> { None }
    fn inspector(&self, _: WindowId) -> Option<InspectorModel> {
        Some(InspectorModel::from([(
            "expression".into(),
            self.definition.expression.clone(),
        )]))
    }
    fn set_property(
        &mut self,
        _: WindowId,
        key: &str,
        value: &str,
    ) -> std::result::Result<(), EditError> {
        if key != "expression" || value.len() > 64 {
            return Err(EditError::Rejected);
        }
        if !self.enabled(&CommandId("formula.apply".into())) {
            return Err(EditError::Rejected);
        }
        *self.result.get_mut() = None;
        value.clone_into(&mut self.definition.expression);
        Ok(())
    }
}

/// Build the contextual view only after checking every selected operand.
pub(super) fn run(
    store: LocalStore,
    consent: Consent,
    open: Open,
    interactive: bool,
) -> Result<Value> {
    let project = store.snapshot()?;
    let Some(caption) = open.formula.caption(&project, &consent, &open.host) else {
        return Ok(json!({"tools":[]}));
    };
    let panel = Panel {
        store,
        project,
        consent,
        definition: open.formula,
        caption,
        result: RefCell::default(),
        commands: [
            CommandId("formula.apply".into()),
            CommandId("app.quit".into()),
        ],
    };
    display(panel, interactive).map_err(|_| Error::Presentation)?
}

/// Resource parsing, native setup and event delivery are presentation failures.
fn display(
    panel: Panel,
    interactive: bool,
) -> std::result::Result<Result<Value>, Box<dyn std::error::Error>> {
    let resources = MemorySource::new([
        (
            ResourcePath::new("formula.escutcheon.kdl")?,
            include_str!("../resources/formula.escutcheon.kdl").into(),
        ),
        (
            ResourcePath::new("locales/en-GB/formula.ftl")?,
            include_str!("../resources/locales/en-GB/formula.ftl").into(),
        ),
    ]);
    let bundle = compile(&resources, &LocaleChain::new(&["en-GB"])?)?;
    let layout = Arc::new(crate::page::text_layout()?);
    let mut session = Session::new(panel, bundle, layout)?;
    let mode = if interactive {
        Mode::Interactive
    } else {
        Mode::Replay(vec![Input::Key("Ctrl+S".into(), None)])
    };
    cabochon_clerestory_hosted::run(&mut session, "formula", mode)?;
    Ok(session
        .application()
        .result
        .take()
        .unwrap_or(Ok(json!({"state":"cancelled"}))))
}

#[cfg(test)]
mod tests {
    //! Keep the last accepted edit and never render operational error details.
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::{Application, CommandId, Consent, Error, LocalStore, Panel, WindowId, json};

    #[rstest]
    fn rejected_edit() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let mut panel = Panel {
            store: LocalStore::open(dir.path().to_str().ok_or("project path")?)?,
            consent: Consent::parse(std::iter::empty())?,
            definition: serde_json::from_value(json!({"sources":[],"expression":"a"}))?,
            caption: String::new(),
            project: cabochon_store::Project::default().into(),
            result: Some(Err(Error::Missing)).into(),
            commands: [
                CommandId("formula.apply".into()),
                CommandId("app.quit".into()),
            ],
        };
        assert_eq!(panel.status().as_deref(), Some("failed"), "private failure");
        for (key, text) in [
            ("selection", "b"),
            ("expression", &"a".repeat(65)),
            ("expression", "b"),
        ] {
            let result = panel.set_property(WindowId(1), key, text);
            assert_eq!(result.is_err(), true, "invalid field");
            assert_eq!(panel.definition.expression, "a", "preserve accepted edit");
        }
        Ok(())
    }
}
