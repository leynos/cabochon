//! Distinguish routing, capability and provider data failures before mutation.
use cabochon_store::{Batch, Edit as Mutation, Metadata, Project, fresh};
use pretty_assertions::assert_eq;

use super::*;

/// Reuse the public read route even when the envelope has been damaged.
fn read(
    host: &Host,
    project: &Project,
    method: &str,
) -> Result<Result<Balance, CurrencyError>, Failure> {
    let (broker, call, policy) = host.session(method)?;
    let grant = broker.issue(&call, policy)?;
    let attempt = Attempt {
        call: &call,
        grant: Some(&grant),
    };
    Ok(Invocation {
        definition: &host.route,
        broker: &broker,
        attempt,
    }
    .read(project, &mut None))
}

#[rstest]
#[case(br#"{"minor":1,"base":"EUR"}"#)]
#[case(br#"{"minor":1.25,"base":"GBP"}"#)]
#[case(br#"{"not-an-amount":true}"#)]
#[case(&vec![b' ';65537])]
fn reject_malformed(#[case] bytes: &[u8]) -> Result<(), Failure> {
    let (host, _) = install(direct()?)?;
    let mut store = host.open()?;
    let snapshot = store.snapshot()?;
    let parent = snapshot.head(host.object).ok_or("balance")?;
    let meta = snapshot.metadata(parent).ok_or("metadata")?.clone();
    let change = Mutation::replace(host.object, parent, host.edit, (meta, bytes.into()));
    store.commit(&Batch::new(vec![change]), || true)?;
    let project = store.snapshot()?;
    let result = read(&host, &project, "amount.read")?;
    assert_eq!(
        matches!(result, Err(CurrencyError::Malformed)),
        true,
        "malformed balance accepted"
    );
    assert_eq!(
        store.snapshot()?.head(host.object),
        Some(host.edit),
        "error mutated head"
    );
    Ok(())
}

#[rstest]
fn binding_mismatch() -> Result<(), Failure> {
    let (host, _) = install(direct()?)?;
    let mut store = host.open()?;
    let result = read(&host, &Project::default(), "amount.read")?;
    assert_eq!(
        matches!(result, Err(CurrencyError::Missing)),
        true,
        "invented balance"
    );
    let snapshot = store.snapshot()?;
    let parent = snapshot.head(host.object).ok_or("head")?;
    let meta = Metadata::new(1, b"new selector", vec![])?;
    let change = Mutation::replace(host.object, parent, host.edit, (meta, vec![1].into()));
    store.commit(&Batch::new(vec![change]), || true)?;
    let project = store.snapshot()?;
    let result_after = read(&host, &project, "amount.read")?;
    assert_eq!(
        matches!(result_after, Err(CurrencyError::Provider)),
        true,
        "unexpected provider contract"
    );
    Ok(())
}

#[rstest]
#[case("amount.read", Access::Read, false, CurrencyError::Provider)]
#[case(
    "amount.replace",
    Access::Read,
    false,
    CurrencyError::Denied(Denial::ReadOnly)
)]
#[case(
    "amount.replace",
    Access::Write,
    false,
    CurrencyError::Denied(Denial::MissingTransaction)
)]
#[case(
    "amount.replace",
    Access::Write,
    true,
    CurrencyError::Denied(Denial::Expired)
)]
fn before_publication(
    #[case] method: &str,
    #[case] access: Access,
    #[case] active: bool,
    #[case] expected: CurrencyError,
) -> Result<(), Failure> {
    let (host, _) = install(direct()?)?;
    let mut store = host.open()?;
    let project = store.snapshot()?;
    let old = project.head(host.object).ok_or("balance")?;
    let clock = SharedManualMonotonicClock::new(Instant::now());
    let mut broker = Broker::new(
        Registry::from_declarations(host.route.declarations())?,
        clock.clone(),
    );
    let (_, mut call, mut policy) = host.session(method)?;
    let [read, _] = host.route.declarations();
    broker.bind(host.object, read.provider);
    policy.access = access;
    policy.expires = clock.now() + Duration::from_secs(1);
    if active {
        let id = TransactionId::new(NonZeroU64::MIN);
        broker.begin(id, call.subject, call.object)?;
        call.transaction = Some(id);
    }
    let grant = broker.issue(&call, policy)?;
    let attempt = Attempt {
        call: &call,
        grant: Some(&grant),
    };
    let invocation = Invocation {
        definition: &host.route,
        broker: &broker,
        attempt,
    };
    let update = Update {
        parent: Parent::Replace(old),
        balance: Balance {
            revision: fresh()?,
            amount: Minor(5),
        },
    };
    let result = invocation
        .prepare(&project, update, &mut None)
        .and_then(|pending| {
            clock.advance(Duration::from_secs(1));
            pending.publish(&mut store, &mut None)
        });
    assert_eq!(
        result.expect_err("update accepted").to_string(),
        expected.to_string(),
        "denial reason"
    );
    assert_eq!(
        store.snapshot()?.export(),
        project.export(),
        "failed write changed history"
    );
    Ok(())
}
