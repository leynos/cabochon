//! Exercise one participant with a coordinator-owned in-memory decision.

use std::{
    num::NonZeroU64,
    time::{Duration, Instant},
};

use cabochon_enfilade::{ObjectId, ProviderId, Revision, Token};
use cabochon_provider_testkit::{Driver, Outcome, Request, View};
use cabochon_runtime::{Attempt, Broker, Call, Denial, Policy, SelectorId, Subject, TransactionId};
use monotony::{MonotonicClock, test_util::SharedManualMonotonicClock};
use serde::{Deserialize, Serialize};

use super::{Access, Definition, Error, Kind};

/// Value exchanged across language bindings.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub(super) struct Amount {
    pub(super) base: String,
    pub(super) minor: i64,
}

/// Same immutable bytes before and after a simulated restart.
#[derive(Serialize, Deserialize)]
struct Stored {
    amount: Amount,
    extension: Vec<u8>,
}

/// A prepared candidate is private until a decision exists.
struct Candidate {
    revision: Revision,
    bytes: Vec<u8>,
    committed: bool,
}

/// Broker session for a single test subject.
type Session = Broker<SharedManualMonotonicClock>;

/// The test controls revision allocation for comparison with the fixture.
pub(super) struct Host {
    pub(super) definition: Definition,
    broker: Session,
    policy: Policy,
    pub(super) object: ObjectId,
    revision: Revision,
    next: Revision,
    data: Vec<u8>,
    candidate: Option<Candidate>,
    entries: usize,
    sequence: u64,
}

/// New session after dropping all authorizations.
fn bind(definition: &Definition, object: ObjectId) -> Result<(Session, Policy), Error> {
    let clock = SharedManualMonotonicClock::new(Instant::now());
    let policy = Policy {
        expires: clock.now() + Duration::from_secs(30),
        access: Access::Write,
        delegable: false,
    };
    let mut broker = Broker::new(definition.registry()?, clock);
    broker.bind(object, ProviderId::try_new(definition.provider)?);
    Ok((broker, policy))
}

/// Parse the shared example's byte-order token.
pub(super) fn token<T: Token>(hex: &str) -> Result<T, Error> {
    Ok(T::from_bytes(hex::FromHex::from_hex(hex)?)?)
}

impl Host {
    /// Install a definition against the common initial state.
    pub(super) fn seed(definition: Definition, example: &super::Example) -> Result<Self, Error> {
        let object = token(&example.object)?;
        let (broker, policy) = bind(&definition, object)?;
        let data = serde_json::to_vec(&Stored {
            amount: example.amount(example.minor),
            extension: example.extension.future.clone(),
        })?;
        Ok(Self {
            definition,
            broker,
            policy,
            object,
            revision: token(&example.revision)?,
            next: token(&example.edit.revision)?,
            data,
            candidate: None,
            entries: 0,
            sequence: 0,
        })
    }

    /// Construct the authenticated route separately from its authority.
    fn call(&self, selector: &str, transaction: Option<TransactionId>) -> Result<Call, Error> {
        Ok(Call {
            subject: Subject::new(NonZeroU64::MIN),
            object: self.object,
            selector: SelectorId::try_new(selector)?,
            transaction,
        })
    }

    /// Reject missing or insufficient authority before entering the handler.
    pub(super) fn probe(&mut self, access: Access) -> Result<(), Error> {
        let call = self.call(self.definition.write, None)?;
        let grant = self.broker.issue(
            &call,
            Policy {
                access,
                ..self.policy
            },
        )?;
        self.broker.dispatch(
            Attempt {
                call: &call,
                grant: Some(&grant),
            },
            &mut None,
            |_| self.entries += 1,
        )?;
        Ok(())
    }

    /// Start a new edit under the subject's transaction.
    fn start(&mut self) -> Result<Call, Error> {
        self.sequence = self.sequence.checked_add(1).ok_or("transaction overflow")?;
        let id = TransactionId::new(NonZeroU64::new(self.sequence).ok_or("zero transaction")?);
        let call = self.call(self.definition.write, Some(id))?;
        self.broker.begin(id, call.subject, self.object)?;
        Ok(call)
    }

    /// Preserve the extension when the provider changes the known amount.
    fn prepare(
        &mut self,
        request: Request,
        expected: Revision,
        value: &Amount,
    ) -> Result<Outcome, Error> {
        if self.revision != expected {
            return Ok(Outcome::Conflict);
        }
        if value.base != self.definition.base {
            return Err("wrong base".into());
        }
        let mut record: Stored = serde_json::from_slice(&self.data)?;
        record.amount = value.clone();
        if let Some(methods) = &self.definition.dynamic {
            record.amount.minor = methods.replace(self.definition.base, value)?;
        }
        let committed = request == Request::Commit;
        self.candidate = Some(Candidate {
            revision: self.next,
            bytes: serde_json::to_vec(&record)?,
            committed,
        });
        Ok(if committed {
            Outcome::Committed(self.next)
        } else {
            Outcome::Prepared
        })
    }
}

impl Driver for Host {
    type Descriptor = Vec<(String, Access, Kind, Kind)>;
    type Value = Amount;
    type Error = Error;

    fn discover(&self) -> Result<Self::Descriptor, Error> {
        Ok(self
            .broker
            .discover(self.object)
            .into_iter()
            .map(|r| (r.selector.as_ref().to_owned(), r.access, r.input, r.result))
            .collect())
    }

    fn read(&self) -> Result<View<Amount>, Error> {
        let call = self.call(self.definition.read, None)?;
        let grant = self.broker.issue(&call, self.policy)?;
        let mut stored: Stored = self.broker.dispatch(
            Attempt {
                call: &call,
                grant: Some(&grant),
            },
            &mut None,
            |_| serde_json::from_slice(&self.data),
        )??;
        if let Some(methods) = &self.definition.dynamic {
            methods.read(&mut stored.amount)?;
        }
        Ok(View {
            object: self.object,
            revision: self.revision,
            value: stored.amount,
            extension: stored.extension,
        })
    }

    fn entries(&self) -> usize { self.entries }

    fn write(
        &mut self,
        request: Request,
        expected: Revision,
        value: &Amount,
    ) -> Result<Outcome, Error> {
        let call = self.start()?;
        let grant = (request != Request::Unauthorized)
            .then(|| self.broker.issue(&call, self.policy))
            .transpose()?;
        let result = self.broker.dispatch(
            Attempt {
                call: &call,
                grant: grant.as_ref(),
            },
            &mut None,
            |_| self.entries += 1,
        );
        let outcome = match result {
            Err(Denial::MissingGrant) => Ok(Outcome::Denied),
            Err(reason) => Err(reason.into()),
            Ok(()) => self.prepare(request, expected, value),
        };
        self.broker
            .finish(call.transaction.ok_or("missing transaction")?)?;
        outcome
    }

    fn restart(&mut self) -> Result<(), Error> {
        (self.broker, self.policy) = bind(&self.definition, self.object)?;
        if let Some(change) = self.candidate.take().filter(|c| c.committed) {
            self.revision = change.revision;
            self.data = change.bytes;
        }
        Ok(())
    }
}
