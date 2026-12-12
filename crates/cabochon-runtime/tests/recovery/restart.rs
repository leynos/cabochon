//! Replay interrupted materialization and repeated recovery on the finite model.

use std::cell::RefCell;

use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

use super::{Action, Decision, Event, Fault, State};

/// New coordinator with two old heads.
#[fixture]
fn state() -> RefCell<State> {
    let initial = State::default();
    RefCell::new(initial)
}

/// Replay a finite schedule with the conforming storage contract.
fn replay(state: &RefCell<State>, actions: &[Action]) {
    for &action in actions {
        state.borrow_mut().advance(action, Fault::None);
    }
}

#[given("a commit with only the first head installed")]
fn install(state: &RefCell<State>) {
    replay(
        state,
        &[
            Action::Left(Event::Prepare),
            Action::Right(Event::Prepare),
            Action::Commit,
            Action::Left(Event::Clean),
        ],
    );
    let snapshot = state.borrow();
    assert!(
        snapshot.left.installed && snapshot.right.staged,
        "expected partial installation"
    );
}

#[when("the coordinator restarts while the second provider is offline")]
fn recover(state: &RefCell<State>) {
    replay(
        state,
        &[
            Action::Crash,
            Action::Right(Event::Crash),
            Action::Restart,
            Action::Right(Event::Clean),
        ],
    );
}

#[then("both new values remain visible")]
fn visible(state: &RefCell<State>) {
    let s = state.borrow();
    assert_eq!(s.decision, Decision::Commit, "lost durable decision");
    assert!(
        s.right.offline && s.right.staged,
        "offline candidate missing"
    );
    assert!(
        s.left.visible(s.decision) && s.right.visible(s.decision),
        "mixed generation"
    );
}

#[then("repeated cleanup installs the remaining head exactly once")]
fn finish(state: &RefCell<State>) {
    replay(
        state,
        &[Action::Right(Event::Rejoin), Action::Right(Event::Clean)],
    );
    let installed = *state.borrow();
    assert!(
        installed.right.installed && !installed.right.staged,
        "candidate not released"
    );
    replay(
        state,
        &[Action::Crash, Action::Restart, Action::Right(Event::Clean)],
    );
    assert_eq!(
        *state.borrow(),
        installed,
        "retry changed the recovered snapshot"
    );
}

#[scenario(path = "tests/features/recovery.feature")]
fn recovery(state: RefCell<State>) {}
