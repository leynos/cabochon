//! Verify the distinction between discovery and live invocation authority.

use std::{
    cell::RefCell,
    num::NonZeroU64,
    time::{Duration, Instant},
};

use cabochon_enfilade::{ObjectId, ProviderId, Token};
use cabochon_runtime::{
    Access,
    Attempt,
    Broker,
    Call,
    Denial,
    Grant,
    Kind,
    Policy,
    Registration,
    Registry,
    SelectorId,
    Subject,
};
use monotony::{MonotonicClock, test_util::SharedManualMonotonicClock};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

/// One authorized preview owned by the requesting session.
struct Preview {
    /// Controllable time source.
    clock: SharedManualMonotonicClock,
    /// Session under test.
    broker: Broker<SharedManualMonotonicClock>,
    /// Authenticated request.
    call: Call,
    /// Authority supplied after consent.
    grant: Grant,
}

/// The scenario cannot observe a stale preview from an earlier test.
#[fixture]
fn preview() -> RefCell<Option<Preview>> {
    let empty = None;
    RefCell::new(empty)
}

#[given("an authorized preview with a ten second grant")]
fn authorize(preview: &RefCell<Option<Preview>>) -> Result<(), Box<dyn std::error::Error>> {
    let clock = SharedManualMonotonicClock::new(Instant::now());
    let entry = Registration {
        provider: "example",
        selector: "preview",
        access: Access::Read,
        input: Kind::Unit,
        result: Kind::Text,
    };
    let mut broker = Broker::new(Registry::from_entries([entry])?, clock.clone());
    let call = Call {
        subject: Subject::new(NonZeroU64::MIN),
        object: ObjectId::from_bytes([4; 16])?,
        selector: SelectorId::try_new(entry.selector)?,
        transaction: None,
    };
    broker.bind(call.object, ProviderId::try_new(entry.provider)?);
    let grant = broker.issue(
        &call,
        Policy {
            access: Access::Read,
            expires: clock.now() + Duration::from_secs(10),
            delegable: false,
        },
    )?;
    broker.dispatch(
        Attempt {
            call: &call,
            grant: Some(&grant),
        },
        &mut None,
        |_| (),
    )?;
    preview.replace(Some(Preview {
        clock,
        broker,
        call,
        grant,
    }));
    Ok(())
}

#[when("the preview reaches its expiry instant")]
fn elapse(preview: &RefCell<Option<Preview>>) -> Result<(), &'static str> {
    let state = preview.borrow();
    let p = state.as_ref().ok_or("missing preview")?;
    p.clock.advance(Duration::from_secs(10));
    Ok(())
}

#[then("the preview remains discoverable")]
fn discover(preview: &RefCell<Option<Preview>>) -> Result<(), &'static str> {
    let state = preview.borrow();
    let p = state.as_ref().ok_or("missing preview")?;
    if p.broker.discover(p.call.object).len() != 1 {
        return Err("preview disappeared");
    }
    Ok(())
}

#[then("dispatch records expiry without invoking the provider")]
fn deny(preview: &RefCell<Option<Preview>>) -> Result<(), &'static str> {
    let state = preview.borrow();
    let p = state.as_ref().ok_or("missing preview")?;
    let mut audit = None;
    let mut ran = false;
    let attempt = Attempt {
        call: &p.call,
        grant: Some(&p.grant),
    };
    let decision = p.broker.dispatch(attempt, &mut audit, |_| ran = true);
    if ran || decision != Err(Denial::Expired) {
        return Err("expired preview accepted");
    }
    let event = audit.ok_or("missing decision")?;
    if event.decision != decision || event.provider.as_ref().map(AsRef::as_ref) != Some("example") {
        return Err("incorrect audit event");
    }
    Ok(())
}

#[scenario(path = "tests/features/expiry.feature")]
fn expiry(preview: RefCell<Option<Preview>>) {}
