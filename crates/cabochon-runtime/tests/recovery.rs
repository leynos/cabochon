//! Explore every reachable two-provider publication state under ADR 0015.

use rstest::rstest;
use stateright::{Checker, Model, Property};

/// Durable decision for one transaction.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
enum Decision {
    /// No public effects are permitted.
    #[default]
    Preparing,
    /// Both new versions are authoritative.
    Commit,
    /// The old pair remains authoritative.
    Abort,
}

/// Each independently installed head has a private candidate and a provider.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
struct Slot {
    /// Provider unavailable until restart.
    offline: bool,
    /// Candidate bytes durable in shared storage.
    staged: bool,
    /// The materialized head contains the new version.
    installed: bool,
}

impl Slot {
    /// Readers use the candidate during the gap between decision and cleanup.
    const fn visible(self, decision: Decision) -> bool {
        self.installed || (matches!(decision, Decision::Commit) && self.staged)
    }

    /// Only an online provider with a durable candidate has work to finish.
    const fn ready_for_cleanup(self) -> bool { self.staged && !self.offline }

    /// Each participant may progress or crash independently.
    fn step(&mut self, event: Event, decision: Decision, fault: Fault) {
        match event {
            Event::Prepare if decision == Decision::Preparing && !self.offline => {
                self.staged = true;
                if fault == Fault::EarlyHead {
                    self.installed = true;
                }
            }
            Event::Crash => {
                self.offline = true;
                if fault == Fault::LoseCandidate {
                    self.staged = false;
                }
            }
            Event::Rejoin => self.offline = false,
            Event::Clean if self.ready_for_cleanup() && decision != Decision::Preparing => {
                self.installed = decision == Decision::Commit;
                self.staged = false;
            }
            _ => {}
        }
    }
}

/// Global state separates the journal from independently installed heads.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
struct State {
    /// First participant.
    left: Slot,
    /// Second participant.
    right: Slot,
    /// Persisted outcome.
    decision: Decision,
    /// At least one required revision or authority no longer matches.
    invalidated: bool,
    /// No new coordinator work until recovery.
    down: bool,
    /// Distinguish restart witnesses from ordinary completion.
    recovered: bool,
}

/// Provider-local events, including repeated cleanup.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    /// Durably stage candidate bytes.
    Prepare,
    /// Lose volatile state.
    Crash,
    /// Return to service.
    Rejoin,
    /// Install or discard the durable candidate.
    Clean,
}

/// Coordinator and provider scheduling choices.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    /// Send an event to the first participant.
    Left(Event),
    /// Send an event to the second participant.
    Right(Event),
    /// Fail the last read-set or authority check.
    Invalidate,
    /// Try to publish both candidates.
    Commit,
    /// Cancel before a decision.
    Abort,
    /// Lose the runtime's volatile state.
    Crash,
    /// Fence old work and replay the recorded decision.
    Restart,
}

impl State {
    /// Process requests only while the coordinator is live. A crash before
    /// the durable decision leaves recovery no authority to commit.
    fn advance(&mut self, action: Action, fault: Fault) {
        if self.down {
            self.while_down(action, fault);
            return;
        }
        match action {
            Action::Left(event) => self.left.step(event, self.decision, fault),
            Action::Right(event) => self.right.step(event, self.decision, fault),
            Action::Crash => self.down = true,
            _ if self.decision != Decision::Preparing => {}
            Action::Invalidate => self.invalidated = true,
            Action::Commit => self.decide(),
            Action::Abort => self.decision = Decision::Abort,
            Action::Restart => {}
        }
    }

    /// Provider availability can change while the coordinator is down.
    fn while_down(&mut self, action: Action, fault: Fault) {
        match action {
            Action::Left(event @ (Event::Crash | Event::Rejoin)) => {
                self.left.step(event, self.decision, fault);
            }
            Action::Right(event @ (Event::Crash | Event::Rejoin)) => {
                self.right.step(event, self.decision, fault);
            }
            Action::Restart => {
                self.down = false;
                self.recovered = true;
                if self.decision == Decision::Preparing {
                    self.decision = Decision::Abort;
                }
            }
            _ => {}
        }
    }

    /// The only atomic publication action in the model.
    const fn decide(&mut self) {
        if self.invalidated {
            self.decision = Decision::Abort;
        } else if self.left.staged && self.right.staged {
            self.decision = Decision::Commit;
        }
    }
}

/// Negative controls model broken storage adapters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    /// Follow the specified protocol.
    None,
    /// Publish during the prepare phase.
    EarlyHead,
    /// Volatile staging loses an acknowledged candidate on provider loss.
    LoseCandidate,
}

/// Visibility must match the journal even while the participants disagree
/// about how much cleanup has completed.
const COHERENT: &str = "every visible head matches the decision";

impl Model for Fault {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> { vec![State::default()] }

    fn actions(&self, _: &State, actions: &mut Vec<Action>) {
        for event in [Event::Prepare, Event::Clean, Event::Crash, Event::Rejoin] {
            actions.extend([Action::Left(event), Action::Right(event)]);
        }
        actions.extend([
            Action::Commit,
            Action::Abort,
            Action::Invalidate,
            Action::Crash,
            Action::Restart,
        ]);
    }

    fn next_state(&self, state: &State, action: Action) -> Option<State> {
        let mut next = *state;
        next.advance(action, *self);
        (next != *state).then_some(next)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::<Self>::always(COHERENT, |_, s| {
                let committed = s.decision == Decision::Commit;
                s.left.visible(s.decision) == committed && s.right.visible(s.decision) == committed
            }),
            Property::<Self>::always("atomic prepare", |_, s| {
                s.decision != Decision::Preparing
                    || s.left.visible(s.decision) == s.right.visible(s.decision)
            }),
            Property::<Self>::always("atomic commit", |_, s| {
                s.decision != Decision::Commit
                    || s.left.visible(s.decision) == s.right.visible(s.decision)
            }),
            Property::<Self>::always("failed prerequisites prevent publication", |_, s| {
                !s.invalidated || s.decision != Decision::Commit
            }),
            Property::<Self>::always("restart resolves undecided work", |_, s| {
                !s.recovered || s.decision != Decision::Preparing
            }),
            Property::<Self>::sometimes("commit survives interrupted installation", |_, s| {
                s.recovered && s.left.installed && s.right.staged && s.right.offline
            }),
            Property::<Self>::sometimes("discard both prepares after abort", |_, s| {
                s.decision == Decision::Abort && s.left.staged && s.right.staged
            }),
            Property::<Self>::sometimes("complete materialization", |_, s| {
                s.left.installed && s.right.installed
            }),
        ]
    }
}

#[rstest]
fn no_partial_publication() {
    let checker = Fault::None.checker().spawn_bfs().join();
    checker.assert_properties();
    assert_eq!(
        checker.unique_state_count(),
        64 + 128 + 64,
        "expected all preparing, aborted and committed states"
    );
}

#[rstest]
#[case(Fault::EarlyHead, Decision::Preparing)]
#[case(Fault::LoseCandidate, Decision::Commit)]
fn broken_adapters_have_counterexamples(#[case] fault: Fault, #[case] decision: Decision) {
    let checker = fault.checker().spawn_bfs().join();
    assert!(
        checker.discovery(COHERENT).is_some(),
        "journal mismatch undetected"
    );
    let property = if decision == Decision::Preparing {
        "atomic prepare"
    } else {
        "atomic commit"
    };
    let path = checker
        .discovery(property)
        .expect("missing partial publication");
    let state = path.last_state();
    assert_eq!(state.decision, decision, "unexpected point of failure");
    assert_ne!(
        state.left.visible(decision),
        state.right.visible(decision),
        "witness should expose a mixed snapshot"
    );
}

#[path = "recovery/restart.rs"]
mod restart;
