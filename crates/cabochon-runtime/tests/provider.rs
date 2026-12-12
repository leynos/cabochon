//! Run the external contract through the public broker and history APIs.

use std::{
    num::NonZeroU64,
    time::{Duration, Instant},
};

use cabochon_enfilade::{
    Change,
    History,
    Mutation,
    ObjectId,
    Payload,
    ProviderId,
    Revision,
    Token,
};
use cabochon_provider_testkit::{Driver, Failure, Fixture, Outcome, Request, View, verify};
use cabochon_runtime::{
    Access,
    Attempt,
    Broker,
    Call,
    Denial,
    Kind,
    Policy,
    Registration,
    Registry,
    SelectorId,
    Subject,
    TransactionId,
};
use monotony::{MonotonicClock, test_util::SharedManualMonotonicClock};
use rstest::{fixture, rstest};

#[path = "provider/behaviour.rs"]
mod behaviour;

/// Fixture errors cross only the test boundary.
type Error = Box<dyn std::error::Error>;
/// Discovery includes the method's input, result and access.
type Methods = Vec<(String, Access, Kind, Kind)>;

/// Inject one independent defect per test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    Hidden,
    Unauthorized,
    FailPrepare,
    FailCommit,
    SkipDispatch,
    Reuse,
    PublishEarly,
    LoseCommit,
    Replay,
    AcceptStale,
    Strip,
    Offline,
}

/// Keep the simulated journal separate from the disposable broker session.
struct Provider {
    broker: Broker<SharedManualMonotonicClock>,
    policy: Policy,
    journal: History,
    prepared: Option<Change>,
    committed: bool,
    object: ObjectId,
    entries: usize,
    sequence: u8,
    fault: Fault,
}

/// Route an opaque byte with an unrecognized suffix.
fn session(object: ObjectId) -> Result<(Broker<SharedManualMonotonicClock>, Policy), Error> {
    let clock = SharedManualMonotonicClock::new(Instant::now());
    let policy = Policy {
        expires: clock.now() + Duration::from_secs(10),
        access: Access::Write,
        delegable: false,
    };
    let registry = Registry::from_entries([
        Registration {
            provider: "test.byte",
            selector: "get",
            access: Access::Read,
            input: Kind::Unit,
            result: Kind::Number,
        },
        Registration {
            provider: "test.byte",
            selector: "put",
            access: Access::Write,
            input: Kind::Number,
            result: Kind::Unit,
        },
    ])?;
    let mut broker = Broker::new(registry, clock);
    broker.bind(object, ProviderId::try_new("test.byte")?);
    Ok((broker, policy))
}

#[fixture]
fn sample() -> Result<(Provider, Fixture<Methods, u8>), Error> {
    let object = ObjectId::from_bytes([5; 16])?;
    let (broker, policy) = session(object)?;
    let mut journal = History::default();
    journal.publish(vec![Change {
        object,
        revision: Revision::from_bytes([1; 16])?,
        mutation: Mutation::Create(Payload {
            provider: ProviderId::try_new("test.byte")?,
            bytes: vec![7, 0, 255].into(),
        }),
    }])?;
    let provider = Provider {
        broker,
        policy,
        journal,
        prepared: None,
        committed: false,
        object,
        entries: 0,
        sequence: 1,
        fault: Fault::None,
    };
    let fixture = Fixture {
        object,
        descriptor: vec![
            ("get".into(), Access::Read, Kind::Unit, Kind::Number),
            ("put".into(), Access::Write, Kind::Number, Kind::Unit),
        ],
        before: 7,
        after: 9,
        extension: vec![0, 255],
    };
    Ok((provider, fixture))
}

impl Provider {
    /// Route both calls through the same principal.
    fn call(&self, name: &str, transaction: Option<TransactionId>) -> Result<Call, Error> {
        Ok(Call {
            object: self.object,
            subject: Subject::new(NonZeroU64::MIN),
            selector: SelectorId::try_new(name)?,
            transaction,
        })
    }

    /// The provider understands only the first byte of the stored value.
    fn snapshot(&self) -> Result<View<u8>, Error> {
        let revision = self.journal.head(self.object).ok_or("missing head")?;
        let payload = self
            .journal
            .record(revision)
            .and_then(|r| r.payload.as_ref())
            .ok_or("missing content")?;
        let (&value, tail) = payload.bytes.split_first().ok_or("missing value")?;
        Ok(View {
            object: self.object,
            revision,
            value,
            extension: tail.to_vec(),
        })
    }

    /// Keep dispatch failures distinct from provider conflicts.
    fn enter(&mut self, request: Request) -> Result<Option<TransactionId>, Error> {
        self.sequence = self.sequence.checked_add(1).ok_or("transaction overflow")?;
        let id = TransactionId::new(
            NonZeroU64::new(u64::from(self.sequence)).ok_or("zero transaction")?,
        );
        let call = self.call("put", Some(id))?;
        self.broker.begin(id, call.subject, self.object)?;
        let grant = (request != Request::Unauthorized)
            .then(|| self.broker.issue(&call, self.policy))
            .transpose()?;
        let attempt = Attempt {
            call: &call,
            grant: grant.as_ref(),
        };
        let result = self
            .broker
            .dispatch(attempt, &mut None, |_| self.entries += 1);
        match result {
            Ok(()) => Ok(Some(id)),
            Err(Denial::MissingGrant) => {
                if self.fault == Fault::Unauthorized {
                    self.entries += 1;
                }
                self.broker.finish(id)?;
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Interrupt immediately before or after the decision.
    fn decide(
        &mut self,
        request: Request,
        revision: Revision,
        expected: Revision,
    ) -> Result<Outcome, Error> {
        if request == Request::Prepare {
            if self.fault == Fault::PublishEarly {
                self.install()?;
            }
            return Ok(if self.fault == Fault::FailPrepare {
                Outcome::Denied
            } else {
                Outcome::Prepared
            });
        }
        if self.fault == Fault::SkipDispatch {
            self.entries -= 1;
        }
        self.committed = true;
        Ok(match self.fault {
            Fault::FailCommit => Outcome::Denied,
            Fault::Reuse => Outcome::Committed(expected),
            _ => Outcome::Committed(revision),
        })
    }

    /// Simulate a faulty second recovery that publishes an installed edit again.
    fn replay_installed(&mut self) -> Result<(), Error> {
        let current = self.snapshot()?;
        if current.revision == Revision::from_bytes([1; 16])? {
            return Ok(());
        }
        self.journal.publish(vec![Change {
            object: self.object,
            revision: Revision::from_bytes([99; 16])?,
            mutation: Mutation::Replace {
                expected: current.revision,
                bytes: vec![current.value, 0, 255].into(),
            },
        }])?;
        Ok(())
    }

    /// Materialize exactly the prepared change.
    fn install(&mut self) -> Result<(), Error> {
        let change = self.prepared.take().ok_or("missing prepare")?;
        self.journal.publish(vec![change])?;
        Ok(())
    }
}

impl Driver for Provider {
    type Descriptor = Methods;
    type Value = u8;
    type Error = Error;

    fn discover(&self) -> Result<Methods, Error> {
        Ok(self
            .broker
            .discover(self.object)
            .into_iter()
            .filter(|_| self.fault != Fault::Hidden)
            .map(|r| (r.selector.as_ref().to_owned(), r.access, r.input, r.result))
            .collect())
    }

    fn read(&self) -> Result<View<u8>, Error> {
        let call = self.call("get", None)?;
        let grant = self.broker.issue(&call, self.policy)?;
        self.broker.dispatch(
            Attempt {
                call: &call,
                grant: Some(&grant),
            },
            &mut None,
            |_| self.snapshot(),
        )?
    }

    fn entries(&self) -> usize { self.entries }

    fn write(
        &mut self,
        request: Request,
        expected: Revision,
        value: &u8,
    ) -> Result<Outcome, Error> {
        let Some(id) = self.enter(request)? else {
            return Ok(Outcome::Denied);
        };
        let current = self.snapshot()?;
        if current.revision != expected && self.fault != Fault::AcceptStale {
            self.broker.finish(id)?;
            return Ok(Outcome::Conflict);
        }
        let mut bytes = vec![*value];
        if self.fault != Fault::Strip {
            bytes.extend(current.extension);
        }
        let revision = Revision::from_bytes([self.sequence; 16])?;
        self.prepared = Some(Change {
            object: self.object,
            revision,
            mutation: Mutation::Replace {
                expected,
                bytes: bytes.into(),
            },
        });
        self.decide(request, revision, expected)
    }

    fn restart(&mut self) -> Result<(), Error> {
        if self.fault == Fault::Offline {
            return Err("unavailable".into());
        }
        (self.broker, self.policy) = session(self.object)?;
        if self.committed && self.fault != Fault::LoseCommit {
            self.install()?;
        } else if self.fault == Fault::Replay {
            self.replay_installed()?;
        }
        self.prepared = None;
        self.committed = false;
        Ok(())
    }
}

#[rstest]
#[case(Fault::Hidden, "discovery")]
#[case(Fault::Unauthorized, "capability denial")]
#[case(Fault::FailPrepare, "prepare")]
#[case(Fault::PublishEarly, "query result")]
#[case(Fault::SkipDispatch, "commit dispatch")]
#[case(Fault::FailCommit, "commit")]
#[case(Fault::Reuse, "revision reuse")]
#[case(Fault::LoseCommit, "query result")]
#[case(Fault::Replay, "visible revision")]
#[case(Fault::AcceptStale, "revision conflict")]
#[case(Fault::Strip, "unknown field")]
fn detects_fault(
    sample: Result<(Provider, Fixture<Methods, u8>), Error>,
    #[case] fault: Fault,
    #[case] expected: &str,
) {
    let (mut provider, fixture) = sample.expect("seed provider");
    provider.fault = fault;
    let result = verify(&mut provider, &fixture);
    assert!(
        matches!(result,Err(Failure::Contract(reason)) if reason==expected),
        "expected {expected} for {fault:?}, got {result:?}"
    );
}

#[rstest]
fn preserves_errors(sample: Result<(Provider, Fixture<Methods, u8>), Error>) {
    let (mut provider, mut fixture) = sample.expect("seed provider");
    provider.fault = Fault::Offline;
    assert!(
        matches!(verify(&mut provider,&fixture),Err(Failure::Adapter(error)) if error.to_string()=="unavailable"),
        "restart failure lost"
    );
    fixture.extension.clear();
    assert!(
        matches!(
            verify(&mut provider, &fixture),
            Err(Failure::Contract("indistinguishable fixture"))
        ),
        "empty extension accepted"
    );
}
