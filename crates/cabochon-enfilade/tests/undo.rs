//! Verify stale draft rejection across an undo using public operations.

use std::cell::RefCell;

use cabochon_enfilade::{
    Change,
    History,
    HistoryError,
    Mutation,
    ObjectId,
    Payload,
    ProviderId,
    Revision,
    Token,
};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

/// Allocate one private graph per scenario.
#[fixture]
fn history() -> RefCell<History> {
    let initial = History::default();
    RefCell::new(initial)
}

/// Deterministic token assignment replaces the runtime allocator.
fn publish(
    history: &RefCell<History>,
    token: u8,
    mutation: Mutation,
) -> Result<(), Box<dyn std::error::Error>> {
    let change = Change {
        object: ObjectId::from_bytes([1; 16])?,
        revision: Revision::from_bytes([token; 16])?,
        mutation,
    };
    history.borrow_mut().publish(vec![change])?;
    Ok(())
}

#[given("an amount with an outstanding draft")]
fn create(history: &RefCell<History>) -> Result<(), Box<dyn std::error::Error>> {
    publish(
        history,
        2,
        Mutation::Create(Payload {
            provider: ProviderId::try_new("example.currency")?,
            bytes: vec![10].into(),
        }),
    )
}

#[when("a second editor commits a change and then undoes it")]
fn edit_and_undo(history: &RefCell<History>) -> Result<(), Box<dyn std::error::Error>> {
    let source = Revision::from_bytes([2; 16])?;
    publish(
        history,
        3,
        Mutation::Replace {
            expected: source,
            bytes: vec![20].into(),
        },
    )?;
    publish(
        history,
        4,
        Mutation::Restore {
            expected: Revision::from_bytes([3; 16])?,
            source,
        },
    )
}

/// Resolve a stored body without exposing payloads in error messages.
fn amount(history: &History, token: u8) -> Option<&[u8]> {
    let revision = Revision::from_bytes([token; 16]).ok()?;
    Some(&history.record(revision)?.payload.as_ref()?.bytes)
}

#[then("the original bytes are visible under a new revision")]
fn fresh(history: &RefCell<History>) -> Result<(), Box<dyn std::error::Error>> {
    let graph = history.borrow();
    let object = ObjectId::from_bytes([1; 16])?;
    let restored = Revision::from_bytes([4; 16])?;
    pretty_assertions::assert_eq!(graph.head(object), Some(restored), "undo must publish");
    pretty_assertions::assert_eq!(
        amount(&graph, 3),
        Some([20].as_slice()),
        "intermediate change missing"
    );
    pretty_assertions::assert_eq!(
        amount(&graph, 4),
        Some([10].as_slice()),
        "source bytes changed"
    );
    Ok(())
}

#[then("the outstanding draft conflicts without changing the amount")]
fn stale(history: &RefCell<History>) -> Result<(), Box<dyn std::error::Error>> {
    let object = ObjectId::from_bytes([1; 16])?;
    let draft = Change {
        object,
        revision: Revision::from_bytes([5; 16])?,
        mutation: Mutation::Replace {
            expected: Revision::from_bytes([2; 16])?,
            bytes: vec![30].into(),
        },
    };
    let outcome = history.borrow_mut().publish(vec![draft]);
    pretty_assertions::assert_eq!(
        outcome,
        Err(HistoryError::Conflict),
        "obsolete draft applied"
    );
    fresh(history)
}

#[scenario(path = "tests/features/undo.feature")]
fn undo(history: RefCell<History>) {}
