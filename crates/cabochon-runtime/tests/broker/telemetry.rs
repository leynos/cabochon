//! Observe library spans with a subscriber local to a single dispatch.

use std::sync::mpsc::{Sender, channel};

use tracing::{
    Subscriber,
    span::{Attributes, Id},
};
use tracing_subscriber::{
    Layer,
    layer::{Context, SubscriberExt},
};

use super::{Attempt, Call, Denial, Policy, Session, rstest, session};

/// Record metadata only. No process-wide recorder or subscriber is installed.
struct Capture(Sender<&'static str>);

impl<S: Subscriber> Layer<S> for Capture {
    fn on_new_span(&self, attrs: &Attributes<'_>, _: &Id, _: Context<'_, S>) {
        assert!(
            self.0.send(attrs.metadata().name()).is_ok(),
            "trace receiver dropped"
        );
    }
}

#[rstest]
fn observe_discovery_and_denial(
    session: Result<(Session, Call, Policy), Box<dyn std::error::Error>>,
) {
    let (broker, call, _) = session.expect("session");
    let (events, observed) = channel();
    let subscriber = tracing_subscriber::registry().with(Capture(events));
    tracing::subscriber::with_default(subscriber, || {
        assert_eq!(
            broker.discover(call.object).len(),
            2,
            "expected two methods"
        );
        let attempt = Attempt {
            call: &call,
            grant: None,
        };
        assert_eq!(
            broker.dispatch(attempt, &mut None, |_| ()),
            Err(Denial::MissingGrant),
            "expected denial"
        );
    });
    let names = observed.try_iter().collect::<Vec<_>>();
    assert!(names.contains(&"discover"), "missing discovery span");
    assert!(names.contains(&"dispatch"), "missing dispatch span");
}
