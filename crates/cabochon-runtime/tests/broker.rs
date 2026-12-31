//! Verify that discovery and registration never authorize invocation.

use std::{cell::Cell, num::NonZeroU64, time::Instant};

use cabochon_enfilade::{ObjectId, ProviderId, Token};
use cabochon_runtime::{
    Access,
    Attempt,
    Broker,
    Call,
    Denial,
    Kind,
    Registration,
    Registry,
    SelectorId,
    Subject,
};
use monotony::test_util::SharedManualMonotonicClock;
use rstest::{fixture, rstest};

inventory::submit! {
    Registration{provider:"example.currency",selector:"read",access:Access::Read,input:Kind::Unit,result:Kind::Currency}
}
inventory::submit! {
    Registration{provider:"example.currency",selector:"write",access:Access::Write,input:Kind::Currency,result:Kind::Unit}
}

/// Use a manual clock even for negative decisions.
#[fixture]
fn clock() -> SharedManualMonotonicClock {
    let start = Instant::now();
    SharedManualMonotonicClock::new(start)
}

/// One authenticated subject and a resolved object identity.
#[fixture]
fn read() -> Result<Call, Box<dyn std::error::Error>> {
    Ok(Call {
        subject: Subject::new(NonZeroU64::MIN),
        object: ObjectId::from_bytes([1; 16])?,
        selector: SelectorId::try_new("read")?,
        transaction: None,
    })
}

#[rstest]
fn discovery_alone_cannot_dispatch(
    clock: SharedManualMonotonicClock,
    read: Result<Call, Box<dyn std::error::Error>>,
) {
    let call = read.expect("call");
    let mut broker = Broker::new(Registry::linked().expect("registry"), clock);
    broker.bind(
        call.object,
        ProviderId::try_new("example.currency").expect("provider"),
    );
    let selectors = broker.discover(call.object);
    assert_eq!(
        selectors.iter().map(|s| s.selector).collect::<Vec<_>>(),
        ["read", "write"],
        "linked declarations in selector order"
    );
    let called = Cell::new(false);
    let decision = broker.dispatch(
        Attempt {
            call: &call,
            grant: None,
        },
        &mut None,
        |_| called.set(true),
    );
    assert_eq!(decision, Err(Denial::MissingGrant), "ambient authority");
    assert!(!called.get(), "provider called after denial");
}

use std::time::Duration;

use cabochon_runtime::{Grant, Policy, RegistryError, TransactionId};
use monotony::MonotonicClock;

/// Configured session with one resolved object.
type Session = Broker<SharedManualMonotonicClock>;

/// Shared setup for authority checks.
#[fixture]
fn session(
    clock: SharedManualMonotonicClock,
    read: Result<Call, Box<dyn std::error::Error>>,
) -> Result<(Session, Call, Policy), Box<dyn std::error::Error>> {
    let call = read?;
    let policy = Policy {
        expires: clock.now() + Duration::from_secs(10),
        access: Access::Write,
        delegable: true,
    };
    let mut broker = Broker::new(Registry::linked()?, clock);
    broker.bind(call.object, ProviderId::try_new("example.currency")?);
    Ok((broker, call, policy))
}

/// Check both provider side effects and the caller-owned audit slot.
fn check(broker: &Session, call: &Call, grant: &Grant, expected: Result<(), Denial>) {
    let mut audit = None;
    let mut called = false;
    let actual = broker.dispatch(
        Attempt {
            call,
            grant: Some(grant),
        },
        &mut audit,
        |_| called = true,
    );
    assert_eq!(actual, expected, "wrong dispatch decision");
    assert_eq!(
        called,
        expected.is_ok(),
        "provider callback disagreed with decision"
    );
    assert_eq!(
        audit.as_ref().map(|event| event.decision),
        Some(expected),
        "audit mismatch"
    );
    assert_eq!(
        audit.as_ref().map(|event| &event.call),
        Some(call),
        "audit route lost"
    );
}

#[rstest]
fn registry_rejects_ambiguous_names() {
    let entry = Registration {
        provider: "example",
        selector: "read",
        access: Access::Read,
        input: Kind::Unit,
        result: Kind::Number,
    };
    assert!(
        matches!(
            Registry::from_entries([entry, entry]),
            Err(RegistryError::Duplicate)
        ),
        "ambiguous selector"
    );
    for invalid in [
        Registration {
            provider: "",
            ..entry
        },
        Registration {
            selector: "",
            ..entry
        },
    ] {
        assert!(
            matches!(
                Registry::from_entries([invalid]),
                Err(RegistryError::InvalidKey)
            ),
            "invalid declaration"
        );
    }
}

#[rstest]
fn replacing_a_binding_invalidates_grants(
    session: Result<(Session, Call, Policy), Box<dyn std::error::Error>>,
) {
    let (mut broker, call, policy) = session.expect("session");
    let grant = broker.issue(&call, policy).expect("issue");
    check(&broker, &call, &grant, Ok(()));
    broker.unbind(call.object);
    assert!(
        broker.discover(call.object).is_empty(),
        "removed provider remains visible"
    );
    check(&broker, &call, &grant, Err(Denial::Unavailable));
    broker.bind(
        call.object,
        ProviderId::try_new("example.currency").expect("provider"),
    );
    check(&broker, &call, &grant, Err(Denial::Scope));
    let (other, ..) = session::default().expect("another session");
    check(&other, &call, &grant, Err(Denial::Scope));
}

#[rstest]
fn delegation_is_attenuating(session: Result<(Session, Call, Policy), Box<dyn std::error::Error>>) {
    let (broker, call, policy) = session.expect("session");
    let recipient = Subject::new(NonZeroU64::MAX);
    let limited = Policy {
        access: Access::Read,
        ..policy
    };
    let parent = broker.issue(&call, limited).expect("issue");
    let attempt = Attempt {
        call: &call,
        grant: Some(&parent),
    };
    let child_policy = Policy {
        delegable: false,
        ..limited
    };
    let future = limited.expires + Duration::from_secs(1);
    let expired = limited
        .expires
        .checked_sub(Duration::from_secs(10))
        .expect("start");
    for invalid in [
        limited,
        Policy {
            expires: future,
            ..child_policy
        },
        Policy {
            access: Access::Write,
            ..child_policy
        },
    ] {
        assert!(
            matches!(
                broker.delegate(attempt, recipient, invalid),
                Err(Denial::Delegation)
            ),
            "authority widened"
        );
    }
    assert!(
        matches!(
            broker.issue(
                &call,
                Policy {
                    expires: expired,
                    ..limited
                }
            ),
            Err(Denial::Expired)
        ),
        "issued expired grant"
    );
    assert!(
        matches!(
            broker.delegate(
                attempt,
                recipient,
                Policy {
                    expires: expired,
                    ..child_policy
                }
            ),
            Err(Denial::Expired)
        ),
        "delegated expired grant"
    );
    let child = broker
        .delegate(attempt, recipient, child_policy)
        .expect("attenuated");
    let request = Call {
        subject: recipient,
        ..call.clone()
    };
    check(&broker, &request, &child, Ok(()));
    let again = Attempt {
        call: &request,
        grant: Some(&child),
    };
    assert!(
        matches!(
            broker.delegate(again, call.subject, child_policy),
            Err(Denial::Delegation)
        ),
        "delegated twice"
    );
    parent.revoke();
    check(&broker, &request, &child, Err(Denial::Revoked));
    check(&broker, &call, &parent, Err(Denial::Revoked));
}

#[rstest]
fn mutations_require_a_matching_live_transaction(
    session: Result<(Session, Call, Policy), Box<dyn std::error::Error>>,
) {
    let (mut broker, mut call, policy) = session.expect("session");
    call.selector = SelectorId::try_new("write").expect("selector");
    let grant = broker.issue(&call, policy).expect("issue");
    let tx = TransactionId::new(NonZeroU64::MIN);
    check(&broker, &call, &grant, Err(Denial::MissingTransaction));
    call.transaction = Some(tx);
    check(&broker, &call, &grant, Err(Denial::UnknownTransaction));
    assert_eq!(
        broker.finish(tx),
        Err(Denial::UnknownTransaction),
        "finished unknown transaction"
    );
    broker.begin(tx, call.subject, call.object).expect("begin");
    check(&broker, &call, &grant, Ok(()));
    broker.finish(tx).expect("end");
    check(&broker, &call, &grant, Err(Denial::InactiveTransaction));
    assert_eq!(
        broker.finish(tx),
        Err(Denial::InactiveTransaction),
        "finished twice"
    );
    assert_eq!(
        broker.begin(tx, call.subject, call.object),
        Err(Denial::ReusedTransaction),
        "revived identifier"
    );
    let foreign = TransactionId::new(NonZeroU64::MAX);
    broker
        .begin(foreign, Subject::new(NonZeroU64::MAX), call.object)
        .expect("foreign transaction");
    call.transaction = Some(foreign);
    check(&broker, &call, &grant, Err(Denial::Scope));
}

#[path = "broker/scopes.rs"]
mod scopes;

#[path = "broker/telemetry.rs"]
mod telemetry;

#[rstest]
fn unavailable_routes_and_provider_errors_are_distinct(
    session: Result<(Session, Call, Policy), Box<dyn std::error::Error>>,
) {
    let (mut broker, mut call, policy) = session.expect("session");
    let grant = broker.issue(&call, policy).expect("grant");
    let attempt = Attempt {
        call: &call,
        grant: Some(&grant),
    };
    let mut audit = None;
    let failure: Result<Result<(), &str>, _> =
        broker.dispatch(attempt, &mut audit, |_| Err("provider failure"));
    assert_eq!(failure, Ok(Err("provider failure")), "provider error lost");
    assert_eq!(
        audit.map(|event| event.decision),
        Some(Ok(())),
        "authorized invocation misreported"
    );
    call.selector = SelectorId::try_new("unregistered").expect("valid name");
    check(&broker, &call, &grant, Err(Denial::Unavailable));
    broker.bind(
        call.object,
        ProviderId::try_new("absent").expect("provider"),
    );
    assert!(
        broker.discover(call.object).is_empty(),
        "missing provider yielded methods"
    );
    check(&broker, &call, &grant, Err(Denial::Unavailable));
}
