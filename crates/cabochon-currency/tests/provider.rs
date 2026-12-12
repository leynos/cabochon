//! Editable provider conformance through a real local project.
use std::{
    num::NonZeroU64,
    time::{Duration, Instant},
};

use cabochon_currency::{
    Balance,
    CurrencyError,
    Definition,
    Invocation,
    Minor,
    Parent,
    Presentation,
    Update,
};
use cabochon_enfilade::{ObjectId, Revision, Token};
use cabochon_provider_testkit::{Driver, Fixture, Outcome, Request, View, verify};
use cabochon_runtime::{
    Access,
    Attempt,
    Broker,
    Call,
    Denial,
    Kind,
    Policy,
    Registry,
    SelectorId,
    Subject,
    TransactionId,
};
use cabochon_store::{Decision, LocalStore};
use monotony::{MonotonicClock, test_util::SharedManualMonotonicClock};
use pretty_assertions::assert_eq;
use rstest::rstest;
use serde::Deserialize;

type Failure = Box<dyn std::error::Error>;
type Session = Broker<SharedManualMonotonicClock>;
type Methods = Vec<(String, Access, Kind, Kind)>;

/// Equivalent native declarations supplied independently of the compact parser.
fn direct() -> Result<Definition, CurrencyError> {
    Definition::new(
        "cabochon.currency",
        "GBP",
        ("amount.read", "amount.replace"),
        vec![
            Presentation::new("sterling", "GBP", 1, 1)?,
            Presentation::new("euro", "EUR", 6, 5)?,
        ],
    )
}

/// Keep expected values and identifiers outside either implementation.
#[derive(Deserialize)]
struct Case {
    object: String,
    revision: String,
    minor: i64,
    extension: Extension,
    edit: Edit,
}
#[derive(Deserialize)]
struct Extension {
    future: Vec<u8>,
}
#[derive(Deserialize)]
struct Edit {
    minor: i64,
    revision: String,
}

/// Parse the language-neutral fixture's fixed-width opaque identifiers.
fn token<T: Token>(s: &str) -> Result<T, Failure> {
    Ok(T::from_bytes(
        hex::decode(s)?.try_into().map_err(|_| "token width")?,
    )?)
}

struct Host {
    route: Definition,
    directory: tempfile::TempDir,
    object: ObjectId,
    edit: Revision,
    entries: usize,
}

impl Host {
    /// Each connection recovers before returning any readable handle.
    fn open(&self) -> Result<LocalStore, Failure> {
        Ok(LocalStore::open(
            self.directory.path().to_str().ok_or("tempdir")?,
        )?)
    }

    /// Grants and transactions do not survive rebinding.
    fn session(&self, method: &str) -> Result<(Session, Call, Policy), Failure> {
        let clock = SharedManualMonotonicClock::new(Instant::now());
        let expires = clock.now() + Duration::from_secs(30);
        let registry = Registry::from_declarations(self.route.declarations())?;
        let mut broker = Broker::new(registry, clock);
        let [read, _] = self.route.declarations();
        broker.bind(self.object, read.provider);
        let call = Call {
            object: self.object,
            subject: Subject::new(NonZeroU64::MIN),
            selector: SelectorId::try_new(method)?,
            transaction: None,
        };
        Ok((
            broker,
            call,
            Policy {
                expires,
                access: Access::Write,
                delegable: false,
            },
        ))
    }

    /// Count entries at the authorized dispatch boundary, including conflicts.
    fn change(&mut self, request: Request, update: Update) -> Result<Outcome, Failure> {
        let mut store = self.open()?;
        let snapshot = store.snapshot()?;
        let (mut broker, mut call, policy) = self.session("amount.replace")?;
        let id = TransactionId::new(NonZeroU64::MIN);
        broker.begin(id, call.subject, call.object)?;
        call.transaction = Some(id);
        let grant = broker.issue(&call, policy)?;
        let mut audit = None;
        let attempt = Attempt {
            call: &call,
            grant: (request != Request::Unauthorized).then_some(&grant),
        };
        let invocation = Invocation {
            broker: &broker,
            definition: &self.route,
            attempt,
        };
        let revision = update.balance.revision;
        let prepared = invocation.prepare(&snapshot, update, &mut audit);
        if audit.ok_or("no dispatch record")?.decision.is_ok() {
            self.entries += 1;
        }
        let pending = match prepared {
            Err(CurrencyError::Denied(Denial::MissingGrant)) => return Ok(Outcome::Denied),
            Err(CurrencyError::Conflict) => return Ok(Outcome::Conflict),
            other => other?,
        };
        let key = pending.receipt();
        if request == Request::Prepare {
            grant.revoke();
        }
        let result = pending.publish(&mut store, &mut None);
        if matches!(result, Err(CurrencyError::Denied(Denial::Revoked))) {
            assert_eq!(
                store.decision(key)?,
                Some(Decision::Aborted),
                "pending update revived"
            );
            return Ok(Outcome::Prepared);
        }
        assert_eq!(result?, Decision::Committed, "wrong decision");
        assert_eq!(
            pending.publish(&mut store, &mut None)?,
            Decision::Committed,
            "retry"
        );
        assert_eq!(
            store.decision(key)?,
            Some(Decision::Committed),
            "missing receipt"
        );
        broker.finish(id)?;
        Ok(Outcome::Committed(revision))
    }
}

impl Driver for Host {
    type Descriptor = Methods;
    type Value = Minor;
    type Error = Failure;

    fn discover(&self) -> Result<Methods, Failure> {
        let (broker, call, _) = self.session("amount.read")?;
        Ok(broker
            .discover(call.object)
            .into_iter()
            .map(|m| (m.selector.as_ref().to_owned(), m.access, m.input, m.result))
            .collect())
    }

    fn read(&self) -> Result<View<Minor>, Failure> {
        let (broker, call, policy) = self.session("amount.read")?;
        let grant = broker.issue(&call, policy)?;
        let invocation = Invocation {
            definition: &self.route,
            broker: &broker,
            attempt: Attempt {
                call: &call,
                grant: Some(&grant),
            },
        };
        let snapshot = self.open()?.snapshot()?;
        let balance = invocation.read(&snapshot, &mut None)?;
        let record = snapshot.record(balance.revision).ok_or("missing history")?;
        let bytes = &record.payload.as_ref().ok_or("tombstone")?.bytes;
        let value: serde_json::Value = serde_json::from_slice(bytes)?;
        Ok(View {
            object: record.object,
            revision: balance.revision,
            value: balance.amount,
            extension: serde_json::from_value(value.get("extension").ok_or("extension")?.clone())?,
        })
    }
    fn entries(&self) -> usize { self.entries }
    fn write(
        &mut self,
        request: Request,
        expected: Revision,
        value: &Minor,
    ) -> Result<Outcome, Failure> {
        let update = Update {
            parent: Parent::Replace(expected),
            balance: Balance {
                amount: *value,
                revision: self.edit,
            },
        };
        self.change(request, update)
    }
    fn restart(&mut self) -> Result<(), Failure> {
        self.open()?.snapshot()?;
        Ok(())
    }
}

/// Seed each clean directory with the identical external case.
fn install(route: Definition) -> Result<(Host, Fixture<Methods, Minor>), Failure> {
    let case: Case =
        serde_json::from_str(include_str!("../../../tests/fixtures/currency-v1.json"))?;
    let object = token(&case.object)?;
    let mut host = Host {
        route,
        directory: tempfile::tempdir()?,
        object,
        entries: 0,
        edit: token(&case.edit.revision)?,
    };
    let fixture = Fixture {
        object,
        before: Minor(case.minor),
        after: Minor(case.edit.minor),
        extension: case.extension.future,
        descriptor: vec![
            (
                "amount.read".into(),
                Access::Read,
                Kind::Unit,
                Kind::Currency,
            ),
            (
                "amount.replace".into(),
                Access::Write,
                Kind::Currency,
                Kind::Unit,
            ),
        ],
    };
    let revision = token(&case.revision)?;
    let update = Update {
        balance: Balance {
            revision,
            amount: fixture.before,
        },
        parent: Parent::Create(fixture.extension.clone()),
    };
    assert_eq!(
        host.change(Request::Commit, update)?,
        Outcome::Committed(revision),
        "seed failed"
    );
    Ok((host, fixture))
}

#[rstest]
#[case(true)]
#[case(false)]
fn both_bindings(#[case] native: bool) -> Result<(), Failure> {
    let source = include_str!("../currency.selectors").to_owned();
    let compact = Definition::parse(&source)?;
    drop(source);
    let rust = direct()?;
    assert_eq!(compact, rust, "route divergence");
    let (start, end) = if native {
        (rust, compact)
    } else {
        (compact, rust)
    };
    let (mut host, fixture) = install(start)?;
    verify(&mut host, &fixture).map_err(|e| format!("provider conformance: {e:?}"))?;
    host.route = end;
    let reopened = host.read()?;
    assert_eq!(reopened.revision, host.edit, "replacement lost");
    assert_eq!(
        host.route.format("euro", reopened.value)?,
        "EUR 18.00",
        "cross-route projection"
    );
    Ok(())
}

#[path = "provider/failures.rs"]
mod failures;
