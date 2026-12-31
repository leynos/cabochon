//! Independent ring and transient-surface model driven by generated inputs.

use cabochon_clerestory::{Availability, Element, Input};
use proptest::prelude::*;
use proptest_state_machine::{ReferenceStateMachine, StateMachineTest, prop_state_machine};

use crate::support::{App, Error, Rig};

#[derive(Debug, Clone, Default)]
struct Model {
    /// Index in the underlying ring including disabled stops.
    position: u8,
    /// Whether export can be focused.
    blocked: bool,
    /// A dialog has one stop. File has two enabled items.
    surface: Option<Element>,
}

#[derive(Debug, Clone)]
enum Action {
    /// Tab direction.
    Tab(bool),
    /// Pointer to export.
    Click,
    /// Change availability of export.
    Set(Availability),
    /// About shortcut.
    Dialog,
    /// File menu.
    File,
    /// Cancel.
    Escape,
}

impl Model {
    /// Move along the explicit four-element fixture ring.
    const fn advance(&mut self, back: bool) {
        if let Some(Element::Item(_, item)) = self.surface.as_mut() {
            *item = if *item == 0 { 2 } else { 0 };
        }
        if self.surface.is_some() {
            return;
        }
        self.position = match (back, self.position) {
            (true, 0) => 3,
            (false, 3) => 0,
            (true, 2) if self.blocked => 0,
            (false, 0) if self.blocked => 2,
            (true, n) => n - 1,
            (false, n) => n + 1,
        };
    }

    /// Calculate the observable focus independently of the traversal implementation.
    fn owner(&self) -> Element {
        self.surface.clone().unwrap_or(match self.position {
            0 => Element::Canvas,
            1 => Element::Body(0),
            2 => Element::Body(1),
            _ => Element::Inspector(0),
        })
    }
}

impl ReferenceStateMachine for Model {
    type State = Self;
    type Transition = Action;

    fn init_state() -> BoxedStrategy<Self> { Just(Self::default()).boxed() }
    fn transitions(_: &Self) -> BoxedStrategy<Action> {
        prop_oneof![
            any::<bool>().prop_map(Action::Tab),
            Just(Action::Click),
            Just(Action::Set(Availability::Enabled)),
            Just(Action::Set(Availability::Hidden)),
            Just(Action::Set(Availability::Disabled)),
            Just(Action::Dialog),
            Just(Action::File),
            Just(Action::Escape),
        ]
        .boxed()
    }

    fn apply(mut state: Self, action: &Action) -> Self {
        match action {
            Action::Tab(back) => state.advance(*back),
            Action::Set(value) => state.blocked = *value != Availability::Enabled,
            Action::Escape => state.surface = None,
            Action::File if !matches!(state.surface, Some(Element::Dialog(..))) => {
                state.surface = Some(Element::Item(0, 0));
            }
            Action::Dialog if state.surface.is_none() => {
                state.surface = Some(Element::Dialog("about".into(), 0));
            }
            Action::Click if state.surface.is_none() && !state.blocked => state.position = 1,
            _ => {}
        }
        if matches!(
            (&state.surface, state.position, state.blocked),
            (None, 1, true)
        ) {
            state.position = 0;
        }
        state
    }
}

impl StateMachineTest for Model {
    type Reference = Self;
    type SystemUnderTest = Result<Rig, Error>;
    fn init_test(_: &Self) -> Self::SystemUnderTest { Rig::new(App::default()) }
    fn apply(sut: Self::SystemUnderTest, _: &Self, action: Action) -> Self::SystemUnderTest {
        let mut rig = sut?;
        match action {
            Action::Tab(true) => rig.key("Shift+Tab"),
            Action::Tab(false) => rig.key("Tab"),
            Action::Click => rig.send(Input::Focus(Element::Body(0))),
            Action::Set(state) => rig.send(Input::Availability(Element::Body(0), state)),
            Action::Escape => rig.key("Escape"),
            Action::Dialog => rig.key("F1"),
            Action::File => rig.send(Input::Menu(0)),
        }?;
        Ok(rig)
    }
    fn check_invariants(sut: &Self::SystemUnderTest, model: &Self) {
        let actual = sut
            .as_ref()
            .map(|rig| rig.session.focus(rig.id))
            .map_err(ToString::to_string);
        pretty_assertions::assert_eq!(
            actual,
            Ok(Some(&model.owner())),
            "focus diverged for {model:?}"
        );
    }
}

prop_state_machine! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn focus_and_modality(sequential 1..33 => Model);
}
