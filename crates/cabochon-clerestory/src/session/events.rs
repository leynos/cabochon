//! Translate host input into navigation or a single command request.

use cabochon_escutcheon::{CommandId, ResourceBundle};

use super::{Surface, route::enabled};
use crate::{Application, Element, Input, Overlay, Target, ViewContext, navigation::step};

impl Surface {
    /// Filter stale and inactive targets, including on return from a dialog.
    pub(super) fn reconcile(&mut self, app: &impl Application, bundle: &ResourceBundle) {
        let stops = self.nav.stops(|id| enabled(app, bundle, id));
        if !self.nav.focus.as_ref().is_some_and(|id| stops.contains(id)) {
            self.nav.focus = stops.first().cloned();
        }
    }

    /// Configuration and close requests still apply to inactive windows.
    pub(super) fn event(
        &mut self,
        input: Input,
        app: &impl Application,
        bundle: &ResourceBundle,
    ) -> Option<CommandId> {
        match input {
            Input::Configure(size, scale) => {
                self.view = Some(ViewContext {
                    window: self.id,
                    size,
                    scale,
                });
                self.dirty = None;
            }
            Input::Redraw => self.dirty = None,
            Input::Close => return Some(CommandId("window.close".into())),
            Input::Focused(value) => self.focused = value,
            Input::Availability(id, state) => self.nav.set(id, state),
            other if self.focused => return self.interact(other, app, bundle),
            _ => {}
        }
        None
    }

    /// Pointer and keyboard input share the same ordered set of available controls.
    fn interact(
        &mut self,
        input: Input,
        app: &impl Application,
        bundle: &ResourceBundle,
    ) -> Option<CommandId> {
        let stops = self.nav.stops(|id| enabled(app, bundle, id));
        match input {
            Input::Focus(id) if stops.contains(&id) => self.nav.focus = Some(id),
            Input::Activate(id) if stops.contains(&id) => {
                self.nav.focus = Some(id);
                return self.activate();
            }
            Input::Menu(index) => self.menu(index, bundle),
            Input::Key(logical, latin) => {
                return self.key((&logical, latin.as_deref()), &stops, bundle);
            }
            _ => {}
        }
        None
    }

    /// Do not open a background menu over a modal surface.
    fn menu(&mut self, index: usize, bundle: &ResourceBundle) {
        if matches!(self.nav.overlay, Some(Overlay::Dialog(_))) {
            return;
        }
        if index < self.menu_count(bundle) {
            self.nav.open(Overlay::Menu(index));
        }
    }

    /// Count menus belonging to this window only.
    fn menu_count(&self, bundle: &ResourceBundle) -> usize {
        let model = &bundle.declarations;
        model
            .windows
            .get(&self.key)
            .and_then(|window| model.menus.get(&window.menu))
            .map_or(0, Vec::len)
    }

    /// Dismiss menus before offering their command, so focus matches the shortcut.
    fn activate(&mut self) -> Option<CommandId> {
        let target = self.nav.targets.get(self.nav.focus.as_ref()?)?;
        let Target::Command(command) = target else {
            return None;
        };
        let id = command.clone();
        if matches!(self.nav.overlay, Some(Overlay::Menu(_))) {
            self.nav.dismiss();
        }
        Some(id)
    }

    /// Transient surfaces consume every key before global shortcuts.
    fn key(
        &mut self,
        chord: (&str, Option<&str>),
        stops: &[Element],
        bundle: &ResourceBundle,
    ) -> Option<CommandId> {
        let (logical, latin) = chord;
        match logical {
            "Escape" => return self.escape(),
            "Enter" | "Space" => return self.activate(),
            "Tab" | "Shift+Tab" => {
                self.nav.focus = step(stops, self.nav.focus.as_ref(), logical == "Shift+Tab");
            }
            _ => match self.nav.overlay {
                Some(Overlay::Menu(index)) => self.arrow(index, logical, (stops, bundle)),
                Some(Overlay::Dialog(_)) => {}
                None => {
                    return bundle
                        .declarations
                        .commands
                        .values()
                        .find(|spec| {
                            spec.shortcuts
                                .iter()
                                .any(|shortcut| shortcut.matches(logical, latin))
                        })
                        .map(|spec| spec.id.clone());
                }
            },
        }
        None
    }

    /// Escape is a cancellable dialog action and a local menu dismissal.
    fn escape(&mut self) -> Option<CommandId> {
        if matches!(self.nav.overlay, Some(Overlay::Dialog(_))) {
            return Some(CommandId("dialog.cancel".into()));
        }
        self.nav.dismiss();
        None
    }

    /// Moving to an adjacent menu keeps the original return address.
    fn arrow(&mut self, index: usize, key: &str, scope: (&[Element], &ResourceBundle)) {
        let count = self.menu_count(scope.1);
        match key {
            "Up" | "Down" => self.nav.focus = step(scope.0, self.nav.focus.as_ref(), key == "Up"),
            "Left" => self.menu(
                index
                    .checked_sub(1)
                    .unwrap_or_else(|| count.saturating_sub(1)),
                scope.1,
            ),
            "Right" => self.menu(if index + 1 == count { 0 } else { index + 1 }, scope.1),
            _ => {}
        }
    }
}
