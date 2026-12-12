//! Switch authoring routes without moving the source or document.

use std::cell::RefCell;

use cabochon_provider_testkit::{Driver, Outcome, Request};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

use super::{COMPACT, Error, History, Host, OBJECTIVE, Placement, direct, example, syntax, token};

/// Keep document storage independent of the mutable language binding.
type Workspace = RefCell<(Host, History)>;

#[fixture]
fn workspace() -> Result<Workspace, Error> {
    let sample = example()?;
    let host = Host::seed(direct::currency(), &sample)?;
    Ok(RefCell::new((host, History::default())))
}

#[given("a Rust currency placement")]
fn insert(workspace: &Workspace) -> Result<(), Error> {
    let (host, document) = &mut *workspace.borrow_mut();
    let placement = example()?.embed;
    placement.insert(document, host)?;
    assert_eq!(
        placement.resolve(host)?,
        "EUR 15.00",
        "unexpected initial amount"
    );
    Ok(())
}

#[when("the selector declaration changes the sterling amount")]
fn edit(workspace: &Workspace) -> Result<(), Error> {
    let host = &mut workspace.borrow_mut().0;
    let sample = example()?;
    host.definition = syntax::parse(COMPACT)?;
    host.restart()?;
    let decision = host.write(
        Request::Commit,
        token(&sample.revision)?,
        &sample.amount(sample.edit.minor),
    )?;
    assert_eq!(
        decision,
        Outcome::Committed(token(&sample.edit.revision)?),
        "declaration edit failed"
    );
    Ok(())
}

#[then("the Objective Rust presentation reflects the edit")]
fn reopen(workspace: &Workspace) -> Result<(), Error> {
    let (host, document) = &mut *workspace.borrow_mut();
    host.definition = syntax::parse(OBJECTIVE)?;
    host.restart()?;
    let sample = example()?;
    let placement = Placement::reopen(document, &sample.embed.document)?;
    assert_eq!(placement, sample.embed, "another placement was created");
    assert_eq!(placement.resolve(host)?, "EUR 18.00", "stale euro amount");
    Ok(())
}

#[scenario(path = "tests/features/authoring.feature")]
fn interoperate(workspace: Result<Workspace, Error>) -> Result<(), Error> { Ok(()) }
