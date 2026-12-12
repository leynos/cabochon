//! Observe library spans with a subscriber local to a single dispatch.

use std::{
    num::NonZeroU64,
    sync::mpsc::{Sender, channel},
};

use cabochon_enfilade::{ObjectId, ProviderId, Token};
use cabochon_runtime::{
    Access,
    Attempt,
    Broker,
    Call,
    Declaration,
    Denial,
    Kind,
    Registry,
    SelectorId,
    Subject,
};
use monotony::StdMonotonicClock;
use rstest::rstest;
use tracing::{
    Subscriber,
    span::{Attributes, Id},
};
use tracing_subscriber::{
    Layer,
    layer::{Context, SubscriberExt},
};

/// The source buffer need not outlive the discovery session.
fn installed() -> Result<(Broker<StdMonotonicClock>, Call), Box<dyn std::error::Error>> {
    let call = Call {
        subject: Subject::new(NonZeroU64::MIN),
        object: ObjectId::from_bytes([2; 16])?,
        selector: SelectorId::try_new("amount.read")?,
        transaction: None,
    };
    let provider = ProviderId::try_new("example.currency")?;
    let name = format!("{}.read", "amount");
    let registration = Declaration {
        provider: provider.clone(),
        selector: SelectorId::try_new(name)?,
        access: Access::Read,
        input: Kind::Unit,
        result: Kind::Currency,
    };
    let mut broker = Broker::new(
        Registry::from_declarations([registration])?,
        StdMonotonicClock,
    );
    broker.bind(call.object, provider);
    Ok((broker, call))
}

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
fn observe_discovery_and_denial() {
    let (broker, call) = installed().expect("installed runtime method");
    let (events, observed) = channel();
    let subscriber = tracing_subscriber::registry().with(Capture(events));
    tracing::subscriber::with_default(subscriber, || {
        assert_eq!(
            broker.discover(call.object).first().map(|m| &m.selector),
            Some(&call.selector),
            "declaration lost after installation"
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
