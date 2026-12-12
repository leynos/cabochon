//! ADR 0005. Explore refresh interleavings with two source values and two locations.
use rstest::rstest;
use stateright::{Checker, Model, Property};

/// A move changes the read token but keeps the semantic address.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
struct Source {
    /// Two possible scalar readings.
    value: bool,
    /// The current location of one stable identity.
    moved: bool,
}

/// Observable states distinguish absence of authority from loss of service.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Status {
    Current,
    Refreshing,
    Stale,
    Broken,
    Denied,
}

/// Volatile work and the last durable success have separate lifetimes.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
struct State {
    source: Source,
    enabled: bool,
    authorized: bool,
    pending: Option<Source>,
    retained: Option<Source>,
    /// Independent monitor of successful, authorized publication events.
    last: Option<Source>,
}

/// Deliberate faults must be distinguishable from the production policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Policy {
    Checked,
    Leak,
    Forget,
    Invent,
}

/// The environment can interrupt any point before a decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Move,
    Change,
    Grant,
    Revoke,
    Crash,
    Recover,
    Read,
    Commit,
    Restart,
}

impl State {
    /// Authorization dominates all other status signals.
    fn status(self) -> Status {
        if !self.authorized {
            return Status::Denied;
        }
        if !self.enabled {
            return Status::Broken;
        }
        if self.pending.is_some() {
            return Status::Refreshing;
        }
        if self.retained == Some(self.source) {
            Status::Current
        } else {
            Status::Stale
        }
    }

    /// Only an authorized caller may inspect a cached value.
    fn visible(self, policy: Policy) -> Option<bool> {
        if self.status() == Status::Denied && policy != Policy::Leak {
            return None;
        }
        self.retained.map(|s| s.value)
    }

    /// A captured candidate is discarded on any change to its read set.
    fn transition(&mut self, event: Event, policy: Policy) {
        match event {
            Event::Change => self.source.value = !self.source.value,
            Event::Move => self.source.moved = !self.source.moved,
            Event::Grant => self.authorized = true,
            Event::Revoke | Event::Restart => self.authorized = false,
            Event::Crash => {
                self.enabled = false;
                if policy == Policy::Forget {
                    self.retained = None;
                }
            }
            Event::Recover => self.enabled = true,
            Event::Read if self.authorized && self.enabled => self.pending = Some(self.source),
            Event::Commit => self.commit(policy),
            Event::Read => {}
        }
        let invalidated = !self.authorized || !self.enabled || self.pending != Some(self.source);
        if invalidated {
            self.pending = None;
        }
    }

    /// The reference monitor samples the source independently at publication.
    fn commit(&mut self, policy: Policy) {
        let Some(candidate) = self.pending.take() else {
            return;
        };
        if !self.authorized || !self.enabled {
            return;
        }
        if candidate != self.source {
            return;
        }
        self.last = Some(self.source);
        self.retained = Some(if policy == Policy::Invent {
            Source {
                value: !candidate.value,
                ..candidate
            }
        } else {
            candidate
        });
    }
}

const PRIVACY: &str = "denied has no value";
const RETENTION: &str = "last successful authorized value survives";

impl Model for Policy {
    type State = State;
    type Action = Event;
    fn init_states(&self) -> Vec<State> { vec![State::default()] }
    fn actions(&self, _: &State, actions: &mut Vec<Event>) {
        actions.extend([
            Event::Move,
            Event::Change,
            Event::Grant,
            Event::Revoke,
            Event::Crash,
            Event::Recover,
            Event::Read,
            Event::Commit,
            Event::Restart,
        ]);
    }
    fn next_state(&self, prior: &State, event: Event) -> Option<State> {
        let mut next = *prior;
        next.transition(event, *self);
        (next != *prior).then_some(next)
    }
    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::<Self>::always(PRIVACY, |p, s| s.authorized || s.visible(*p).is_none()),
            Property::<Self>::always(RETENTION, |_, s| s.retained == s.last),
            Property::<Self>::always("current agrees with source", |p, s| {
                s.status() != Status::Current || s.visible(*p) == Some(s.source.value)
            }),
            Property::<Self>::always("recovery revalidates", |p, s| {
                let mut recovered = *s;
                for event in [Event::Recover, Event::Grant, Event::Read, Event::Commit] {
                    recovered.transition(event, *p);
                }
                recovered.status() == Status::Current
            }),
            Property::<Self>::sometimes("stale after move", |_, s| {
                s.status() == Status::Stale
                    && s.retained.is_some_and(|old| old.moved != s.source.moved)
            }),
            Property::<Self>::sometimes("hidden cache", |_, s| {
                s.status() == Status::Denied && s.retained.is_some()
            }),
            Property::<Self>::sometimes("interrupted refresh", |_, s| {
                s.status() == Status::Broken && s.retained.is_some()
            }),
        ]
    }
}

#[rstest]
fn explore() {
    let checker = Policy::Checked.checker().spawn_bfs().join();
    checker.assert_properties();
    assert_eq!(
        checker.unique_state_count(),
        100,
        "four source states, five retained states, five combinations of availability, authority \
         and pending work"
    );
}

#[rstest]
#[case(Policy::Forget, RETENTION)]
#[case(Policy::Invent, RETENTION)]
#[case(Policy::Leak, PRIVACY)]
fn faulty(#[case] policy: Policy, #[case] property: &'static str) {
    let checker = policy.checker().spawn_bfs().join();
    assert!(checker.discovery(property).is_some(), "missed {policy:?}");
}
