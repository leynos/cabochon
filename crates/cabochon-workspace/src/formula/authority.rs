//! The trusted local host issues short-lived grants independently of project data.
use std::{num::NonZeroU64, time::Duration};

use cabochon_currency::{Definition, Invocation};
use cabochon_enfilade::{ProviderId, Revision};
use cabochon_runtime::{
    Access,
    Attempt,
    Broker,
    Call,
    Grant,
    Kind,
    Policy,
    Registration,
    Registry,
    SelectorId,
    Subject,
    TransactionId,
};
use cabochon_store::Project;
use monotony::{MonotonicClock, StdMonotonicClock};

use super::address::Selection;
use crate::{Error, Result, wire::Key};

inventory::submit! {Registration{provider:"cabochon.note",selector:"entity.read",access:Access::Read,input:Kind::Text,result:Kind::Number}}
inventory::submit! {Registration{provider:"cabochon.frame",selector:"cell.read",access:Access::Read,input:Kind::Text,result:Kind::Number}}
inventory::submit! {Registration{provider:"cabochon.diagram",selector:"vertex.read",access:Access::Read,input:Kind::Text,result:Kind::Number}}
inventory::submit! {Registration{provider:"cabochon.currency",selector:"amount.read",access:Access::Read,input:Kind::Unit,result:Kind::Currency}}
inventory::submit! {Registration{provider:"cabochon.formula",selector:"result.publish",access:Access::Write,input:Kind::Text,result:Kind::Unit}}

/// Exactly one trusted principal for the lifetime of this process request.
type Local = Broker<StdMonotonicClock>;

/// Keep the same handles through evaluation, preparation and final decision.
struct Handle {
    /// Fully scoped request.
    call: Call,
    /// Never serialized.
    grant: Grant,
}

impl Handle {
    /// Only the host can turn explicit consent into a capability.
    fn issue(
        broker: &Local,
        key: Key,
        selector: &str,
        transaction: Option<TransactionId>,
    ) -> Result<Self> {
        let call = Call {
            subject: Subject::new(NonZeroU64::MIN),
            object: key.0,
            selector: SelectorId::try_new(selector).map_err(|_| Error::Invalid)?,
            transaction,
        };
        let policy = Policy {
            access: if transaction.is_some() {
                Access::Write
            } else {
                Access::Read
            },
            delegable: false,
            expires: StdMonotonicClock.now() + Duration::from_secs(30),
        };
        let grant = broker.issue(&call, policy).map_err(|_| Error::Denied)?;
        Ok(Self { call, grant })
    }

    /// Reuse the original grant, including any intervening revocation.
    const fn attempt(&self) -> Attempt<'_> {
        Attempt {
            call: &self.call,
            grant: Some(&self.grant),
        }
    }
}

/// The single owner drops all session authority at request completion.
pub(super) struct Rights {
    /// Holds active provider bindings.
    broker: Local,
    /// Same order as the expression operands.
    reads: Vec<Handle>,
    /// Present only while publishing a new result.
    write: Option<Handle>,
}

/// Resolve the provider from the coordinator, never from displayed text.
fn bind(broker: &mut Local, p: &Project, s: &Selection) -> Result<()> {
    let (owner, _) = s.method().ok_or(Error::Invalid)?;
    let payload = p
        .head(s.id.0)
        .and_then(|r| p.record(r))
        .and_then(|r| r.payload.as_ref())
        .ok_or(Error::Missing)?;
    if payload.provider.as_ref() != owner {
        return Err(Error::Invalid);
    }
    broker.bind(s.id.0, payload.provider.clone());
    Ok(())
}

impl Rights {
    /// Bind each identity once so a second selection on it cannot invalidate the first.
    pub fn new(p: &Project, sources: &[Selection], allowed: &[Key]) -> Result<Self> {
        if !sources.iter().all(|s| allowed.contains(&s.id)) {
            return Err(Error::Denied);
        }
        let mut broker = Broker::new(
            Registry::linked().map_err(|_| Error::Invalid)?,
            StdMonotonicClock,
        );
        let mut reads = vec![];
        for source in sources {
            if broker.discover(source.id.0).is_empty() {
                bind(&mut broker, p, source)?;
            }
            let (_, selector) = source.method().ok_or(Error::Invalid)?;
            reads.push(Handle::issue(&broker, source.id, selector, None)?);
        }
        Ok(Self {
            broker,
            reads,
            write: None,
        })
    }

    /// A separate output capability cannot be used to mutate an operand.
    pub fn begin(&mut self, id: Key) -> Result<()> {
        let transaction = TransactionId::new(NonZeroU64::MIN);
        self.broker.bind(
            id.0,
            ProviderId::try_new("cabochon.formula").map_err(|_| Error::Invalid)?,
        );
        self.broker
            .begin(transaction, Subject::new(NonZeroU64::MIN), id.0)
            .map_err(|_| Error::Denied)?;
        self.write = Some(Handle::issue(
            &self.broker,
            id,
            "result.publish",
            Some(transaction),
        )?);
        Ok(())
    }

    /// Simulate withdrawal at the decision boundary in the hosted exercise.
    pub fn revoke(&self) {
        for handle in &self.reads {
            handle.grant.revoke();
        }
    }

    /// Recheck authority synchronously after durable preparation.
    pub fn valid(&self) -> bool {
        self.reads
            .iter()
            .chain(&self.write)
            .all(|h| self.broker.dispatch(h.attempt(), &mut None, |_| ()).is_ok())
    }

    /// Both observations and historical verification end with this check.
    pub fn check(&self) -> Result<()> { self.valid().then_some(()).ok_or(Error::Denied) }

    /// No payload decoder is invoked before its own grant check.
    pub fn read(&self, p: &Project, index: usize, operand: (&Selection, Revision)) -> Result<i64> {
        let (selection, head) = operand;
        let handle = self.reads.get(index).ok_or(Error::Invalid)?;
        if selection
            .method()
            .is_some_and(|(_, name)| name == "amount.read")
        {
            let definition = Definition::parse(include_str!(
                "../../../cabochon-currency/currency.selectors"
            ))
            .map_err(|_| Error::Invalid)?;
            let invocation = Invocation {
                broker: &self.broker,
                definition: &definition,
                attempt: handle.attempt(),
            };
            return invocation
                .read(p, &mut None)
                .map(|balance| balance.amount.0)
                .map_err(|error| match error {
                    cabochon_currency::CurrencyError::Denied(_) => Error::Denied,
                    _ => Error::Invalid,
                });
        }
        self.broker
            .dispatch(handle.attempt(), &mut None, |_| selection.scalar(p, head))
            .map_err(|_| Error::Denied)?
    }
}

#[cfg(test)]
mod tests {
    //! Revocation between grant issue and selector dispatch must precede decoding.
    use cabochon_store::fresh;
    use rstest::rstest;

    use super::{Handle, Project, ProviderId, Rights, Selection};
    use crate::{Error, formula::Address, wire::Key};

    #[rstest]
    #[case(Address::Balance)]
    #[case(Address::Entity{name:"amount".into()})]
    fn revoked(#[case] address: Address) -> Result<(), Box<dyn std::error::Error>> {
        let p = Project::default();
        let id = Key(fresh()?);
        let selection = Selection { id, address };
        let (owner, selector) = selection.method().ok_or("missing method")?;
        let mut rights = Rights::new(&p, &[], &[])?;
        rights.broker.bind(id.0, ProviderId::try_new(owner)?);
        rights
            .reads
            .push(Handle::issue(&rights.broker, id, selector, None)?);
        pretty_assertions::assert_eq!(rights.valid(), true, "active grant");
        let head = fresh()?;
        let before = rights.read(&p, 0, (&selection, head));
        pretty_assertions::assert_eq!(
            matches!(before, Err(Error::Invalid | Error::Missing)),
            true,
            "missing payload under active grant"
        );
        rights.revoke();
        let result = rights.read(&p, 0, (&selection, head));
        pretty_assertions::assert_eq!(
            matches!(result, Err(Error::Denied)),
            true,
            "denial before missing payload"
        );
        if owner == "cabochon.currency" {
            pretty_assertions::assert_eq!(
                selection.scalar(&p, head).is_err(),
                true,
                "no scalar fallback for money"
            );
        }
        denied_cache(rights, selection, head);
        Ok(())
    }

    fn denied_cache(rights: Rights, selection: Selection, head: super::Revision) {
        use crate::formula::{Candidate, Definition, Relationship};
        let item = Relationship {
            formula: Definition {
                sources: vec![selection],
                expression: "a".into(),
            },
            revisions: vec![crate::wire::token(head)],
            result: 12,
        };
        let candidate = Candidate {
            rights,
            heads: vec![head],
            result: 12,
        };
        assert!(
            matches!(
                item.observe(&Project::default(), head, &candidate),
                Err(Error::Denied)
            ),
            "revoked cache must be hidden even when every revision and value matches"
        );
    }
}
