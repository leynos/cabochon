//! Uncommitted inspector edits must never overwrite the last good frame.
use cabochon_clerestory::{Application, EditError, WindowId};
use cabochon_currency::Definition;
use cabochon_store::LocalStore;
use pretty_assertions::assert_eq;
use rstest::rstest;

use super::{
    Failure,
    project::{Action, Desk, Fields},
    window::Window,
};

#[rstest]
fn inspector_buffer() -> Result<(), Failure> {
    let temp = tempfile::tempdir()?;
    let desk = Desk {
        definition: Some(Definition::parse(include_str!(
            "../../cabochon-currency/currency.selectors"
        ))?),
        store: LocalStore::open(temp.path().to_str().ok_or("directory")?)?,
        read_only: false,
    };
    let page = desk.page()?;
    let mut window = Window::new(
        desk,
        page,
        Fields {
            minor: String::new(),
            view: "euro".into(),
            expected: None,
        },
    );
    window.apply(Action::Create)?;
    let id = WindowId(1);
    let before = window.report()?;
    assert_eq!(
        window.set_property(id, "identity", "other"),
        Err(EditError::Rejected),
        "immutable identifier"
    );
    window
        .set_property(id, "minor", "bad")
        .map_err(|_| "draft")?;
    let issue = window
        .apply(Action::Save)
        .err()
        .ok_or("accepted invalid amount")?;
    assert_eq!(
        issue.to_string(),
        "enter signed integer hundredths",
        "edit feedback"
    );
    assert_eq!(window.report()?, before, "failed save leaked");
    window
        .set_property(id, "minor", "-100")
        .map_err(|_| "minor")?;
    window
        .set_property(id, "view", "sterling")
        .map_err(|_| "view")?;
    window.apply(Action::Save)?;
    window.apply(Action::Insert)?;
    let model = window.inspector(id).ok_or("inspector")?;
    for (key, value) in [
        ("minor", "-100"),
        ("view", "sterling"),
        ("provider", "cabochon.currency"),
        ("read", "amount.read Read Unit -> Currency"),
        ("write", "amount.replace Write Currency -> Unit"),
    ] {
        assert_eq!(
            model.get(key).map(String::as_str),
            Some(value),
            "field {key}"
        );
    }
    Ok(())
}

#[rstest]
fn publication_aborted() {
    let outcome = crate::project::confirmed(cabochon_store::Decision::Aborted);
    assert!(
        matches!(outcome, Err(crate::DeskError::ReadOnly)),
        "aborted decision must preserve the frame"
    );
}

#[rstest]
#[case("source.save", cabochon_clerestory::CommandOutcome::Pass)]
#[case("source.create", cabochon_clerestory::CommandOutcome::Handled)]
fn wrong_shortcut(#[case] command: &str, #[case] outcome: cabochon_clerestory::CommandOutcome) {
    let entry = cabochon_clerestory::shell::Dispatch {
        command: cabochon_escutcheon::CommandId(command.into()),
        responder: None,
        outcome,
    };
    assert!(
        crate::window::check_delivery(Action::Save, &[entry]).is_err(),
        "wrong command reported success"
    );
}
