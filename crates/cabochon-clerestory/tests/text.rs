//! A reference sequence of atomic clusters checks movement and composition.

use cabochon_clerestory::{EditError, Field, ImeEvent};
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use proptest_state_machine::{ReferenceStateMachine, StateMachineTest, prop_state_machine};
use rstest::rstest;

#[rstest]
#[case("a\nb", EditError::Invalid)]
#[case("a\u{2029}b", EditError::Invalid)]
#[case(&"a".repeat(4097),EditError::Limit)]
fn reject_input(#[case] text: &str, #[case] issue: EditError) {
    assert_eq!(
        Field::new(text.into()),
        Err(issue),
        "accepted invalid property"
    );
}

#[rstest]
fn composition() -> Result<(), EditError> {
    let mut field = Field::new("a".into())?;
    field.ime(ImeEvent::Commit("ignored".into()))?;
    field.ime(ImeEvent::Enabled)?;
    field.ime(ImeEvent::Preedit("ni".into(), 1))?;
    assert_eq!(field.preview(), ("ani".into(), 2), "preedit caret");
    assert_eq!(
        field.ime(ImeEvent::Preedit("你".into(), 1)),
        Err(EditError::Invalid),
        "mid-codepoint caret"
    );
    assert_eq!(field.value(), "a", "preedit committed");
    field.key("Escape");
    assert_eq!(field.preview(), ("a".into(), 1), "cancel preedit");
    field.ime(ImeEvent::Preedit("n".into(), 1))?;
    field.ime(ImeEvent::Commit("你".into()))?;
    assert_eq!(
        field.preview(),
        ("a你".into(), 4),
        "commit did not replace preedit"
    );
    Ok(())
}

#[derive(Debug, Clone, Default)]
struct Model {
    /// Independent complete clusters.
    parts: Vec<&'static str>,
    /// Cluster index.
    cursor: usize,
    /// Uncommitted preview.
    composing: bool,
}

#[derive(Debug, Clone)]
enum Operation {
    /// Direct input.
    Insert(&'static str),
    /// Editing chord.
    Key(&'static str),
    /// Composition.
    Draft,
    /// Cancel.
    Disable,
    /// Commit.
    Accept,
}

impl ReferenceStateMachine for Model {
    type State = Self;
    type Transition = Operation;
    fn init_state() -> BoxedStrategy<Self> { Just(Self::default()).boxed() }
    fn transitions(state: &Self) -> BoxedStrategy<Operation> {
        if state.composing {
            return prop_oneof![
                Just(Operation::Accept),
                Just(Operation::Disable),
                Just(Operation::Key("Left"))
            ]
            .boxed();
        }
        prop_oneof![
            4=>proptest::sample::select(vec!["e\u{301}","你","👩‍💻","a","🇬🇧"]).prop_map(Operation::Insert),
            4=>proptest::sample::select(vec!["Left","Right","Home","End","Backspace","Delete"]).prop_map(Operation::Key),
            2=>Just(Operation::Draft),
        ].boxed()
    }
    fn apply(mut state: Self, op: &Operation) -> Self {
        match op {
            Operation::Insert(value) => state.add(value),
            Operation::Accept => state.add("你"),
            Operation::Draft => state.composing = true,
            Operation::Disable => state.composing = false,
            Operation::Key(key) if !state.composing => state.edit(key),
            Operation::Key(_) => {}
        }
        state
    }
}

impl Model {
    /// Commit one logical unit.
    fn add(&mut self, text: &'static str) {
        self.parts.insert(self.cursor, text);
        self.cursor += 1;
        self.composing = false;
    }
    /// Move or erase using vector positions.
    fn edit(&mut self, key: &str) {
        match key {
            "Home" => self.cursor = 0,
            "End" => self.cursor = self.parts.len(),
            "Left" => self.cursor = self.cursor.saturating_sub(1),
            "Right" => self.cursor = self.parts.len().min(self.cursor + 1),
            "Delete" if self.cursor < self.parts.len() => {
                self.parts.remove(self.cursor);
            }
            "Backspace" if self.cursor > 0 => {
                self.cursor -= 1;
                self.parts.remove(self.cursor);
            }
            _ => {}
        }
    }
}

impl StateMachineTest for Model {
    type Reference = Self;
    type SystemUnderTest = Result<Field, EditError>;
    fn init_test(_: &Self) -> Self::SystemUnderTest { Ok(Field::default()) }
    fn apply(sut: Self::SystemUnderTest, _: &Self, op: Operation) -> Self::SystemUnderTest {
        let mut field = sut?;
        match op {
            Operation::Insert(text) => field.insert(text)?,
            Operation::Key(key) => {
                field.key(key);
            }
            Operation::Draft => {
                field.ime(ImeEvent::Enabled)?;
                field.ime(ImeEvent::Preedit("ni".into(), 2))?;
            }
            Operation::Accept => field.ime(ImeEvent::Commit("你".into()))?,
            Operation::Disable => field.ime(ImeEvent::Disabled)?,
        }
        Ok(field)
    }
    fn check_invariants(sut: &Self::SystemUnderTest, model: &Self) {
        let current = sut.as_ref();
        assert_eq!(
            current.map(Field::value),
            Ok(model.parts.concat().as_str()),
            "committed value"
        );
        let mut display = model.parts.clone();
        if model.composing {
            display.insert(model.cursor, "ni");
        }
        let caret = display
            .iter()
            .take(model.cursor + usize::from(model.composing))
            .map(|s| s.len())
            .sum();
        assert_eq!(
            current.map(Field::preview),
            Ok((display.concat(), caret)),
            "preview mismatch"
        );
    }
}

prop_state_machine! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn editing(sequential 1..33 => Model);
}
