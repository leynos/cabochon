//! A portable relationship preserves its identity and leaves consent behind.
use std::cell::OnceCell;

use pretty_assertions::assert_eq;
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};
use serde_json::{Value, json};

use super::{Failure, Project, entity, id, run};

#[derive(Default)]
struct Transfer {
    source: OnceCell<(Vec<u8>, String, Value)>,
    copy: OnceCell<Project>,
}

#[fixture]
fn transfer() -> Transfer {
    // Each scenario owns its copy and the bytes used to import it.
    Transfer::default()
}

#[given("a formula calculated from an approved note")]
fn approved(transfer: &Transfer) -> Result<(), Failure> {
    let p = Project::new()?;
    let note = entity(&p, "Trip", "days=7")?;
    let key = id(&note)?;
    let selection = json!({"id":key,"address":{"kind":"entity","name":"days"}});
    let request = json!({"op":"create","formula":{"expression":"a * 24","sources":[selection]}});
    let result = run(&p, &[key], &request)?;
    assert_eq!(result.get("value"), Some(&json!(168)), "hours");
    transfer
        .source
        .set((p.archive()?, key.into(), result))
        .map_err(|_| "duplicate source".into())
}

#[when("the project is reopened from an exported copy")]
fn reopen(transfer: &Transfer) -> Result<(), Failure> {
    let (bytes, ..) = transfer.source.get().ok_or("missing source")?;
    let copy = Project::new()?;
    copy.bytes("import", bytes)?;
    transfer.copy.set(copy).map_err(|_| "duplicate copy".into())
}

#[then("the result stays private until the source is approved again")]
fn reauthorize(transfer: &Transfer) -> Result<(), Failure> {
    let (bytes, key, original) = transfer.source.get().ok_or("missing source")?;
    let copy = transfer.copy.get().ok_or("missing copy")?;
    let request = json!({"op":"status","id":id(original)?});
    assert_eq!(
        run(copy, &[], &request)?,
        json!({"state":"denied"}),
        "portable grant"
    );
    let restored = run(copy, &[key], &request)?;
    assert_eq!(restored.get("value"), Some(&json!(168)), "hours restored");
    assert_eq!(
        restored.get("revision"),
        original.get("revision"),
        "relationship changed"
    );
    assert_eq!(&copy.archive()?, bytes, "inspection wrote to project");
    Ok(())
}

#[scenario(path = "tests/features/formula.feature")]
fn portable_formula(transfer: Transfer) -> Result<(), Failure> { Ok(()) }
