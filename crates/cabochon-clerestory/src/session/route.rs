//! Responder precedence and the lifecycle effects of accepted commands.

use cabochon_escutcheon::{CommandId, ResourceBundle};

use super::{Effect, SessionError, Surface};
use crate::{
    Application,
    CommandContext,
    CommandOutcome,
    Overlay,
    Responder,
    observe,
    shell::Dispatch,
};

/// Built-ins bypass application registration but never bypass modality.
pub(super) fn enabled(app: &impl Application, bundle: &ResourceBundle, id: &CommandId) -> bool {
    match id.0.as_str() {
        "dialog.ok" | "dialog.cancel" | "window.close" => true,
        _ => bundle
            .declarations
            .commands
            .get(id)
            .is_some_and(|spec| spec.enabled_by_default && app.enabled(id)),
    }
}

impl Surface {
    /// Disabled items have no dispatch record. Record the outcome before teardown.
    pub(super) fn route(
        &mut self,
        id: &CommandId,
        app: &mut impl Application,
        host: &mut super::Delivery<'_>,
    ) -> Result<Effect, SessionError> {
        let offered =
            observe::dispatch(|| enabled(app, host.bundle, id).then(|| self.offer(id, app)));
        let Some((outcome, responder)) = offered else {
            return Ok(Effect::Continue);
        };
        host.shell.dispatched(
            host.id,
            Dispatch {
                command: id.clone(),
                responder,
                outcome,
            },
        );
        self.apply(id, outcome, host.bundle)
    }

    /// A modal intercepts its own controls before the underlying window.
    fn offer(
        &mut self,
        id: &CommandId,
        app: &mut impl Application,
    ) -> (CommandOutcome, Option<Responder>) {
        let focused = self.nav.focus.clone().map(Responder::Focused);
        let modal = matches!(self.nav.overlay, Some(Overlay::Dialog(_)));
        let chain = [
            focused,
            modal.then_some(Responder::Dialog),
            (!modal).then_some(Responder::Window),
            Some(Responder::Application),
        ];
        for responder in chain.into_iter().flatten() {
            let mut context = CommandContext {
                document: self.document.clone(),
                window: self.id,
                responder: responder.clone(),
                dirty: Some(Vec::new()),
            };
            let outcome = app.handle_command(id, &mut context);
            if outcome != CommandOutcome::Pass {
                self.merge_damage(context.dirty);
                return (outcome, Some(responder));
            }
        }
        (CommandOutcome::Pass, None)
    }

    /// Bound retries when presentation fails repeatedly.
    fn merge_damage(&mut self, areas: Option<Vec<cabochon_lapidary::Rect>>) {
        match (&mut self.dirty, areas) {
            (Some(prior), Some(more)) if prior.regions.len() + more.len() <= 64 => {
                prior.regions.extend(more);
            }
            _ => self.dirty = None,
        }
    }

    /// Apply built-in defaults only after the application has had a chance to veto.
    fn apply(
        &mut self,
        id: &CommandId,
        outcome: CommandOutcome,
        bundle: &ResourceBundle,
    ) -> Result<Effect, SessionError> {
        match outcome {
            CommandOutcome::Veto => return Ok(Effect::Continue),
            CommandOutcome::Quit => return Ok(Effect::Quit),
            CommandOutcome::Inspector => self.nav.inspector = !self.nav.inspector,
            CommandOutcome::Panel(key) => {
                if !bundle.declarations.dialogs.contains_key(key) {
                    return Err(SessionError::Unknown);
                }
                self.nav.open(Overlay::Dialog(key.to_owned()));
            }
            CommandOutcome::Dialog(kind) => {
                let (key, _) = bundle
                    .declarations
                    .dialogs
                    .iter()
                    .find(|(_, entry)| entry.0 == kind)
                    .ok_or(SessionError::Unknown)?;
                self.nav.open(Overlay::Dialog(key.clone()));
            }
            _ => match id.0.as_str() {
                "dialog.ok" | "dialog.cancel" => self.nav.dismiss(),
                "window.close" => return Ok(Effect::Close),
                _ => {}
            },
        }
        Ok(Effect::Continue)
    }
}
