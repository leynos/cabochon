//! Transactions tied to the precise authorized invocation.
use cabochon_runtime::{Attempt, Audit, Broker, Declaration};
use cabochon_store::{Batch, Decision, LocalStore, Project, Receipt};
use monotony::MonotonicClock;

use super::{Balance, Definition, Error, Update};

/// Existing call and grant selected by the authenticated host.
pub struct Invocation<'a, C> {
    /// Provider implementing the installed descriptor.
    pub definition: &'a Definition,
    /// Session that owns the grant.
    pub broker: &'a Broker<C>,
    /// Call and optional authority.
    pub attempt: Attempt<'a>,
}

impl<'a, C: MonotonicClock> Invocation<'a, C> {
    /// Check the declared implementation as well as the broker scope.
    fn check(&self, expected: &Declaration, audit: &mut Option<Audit>) -> Result<(), Error> {
        let attempt = Attempt {
            call: self.attempt.call,
            grant: self.attempt.grant,
        };
        let matched = self
            .broker
            .dispatch(attempt, audit, |method| method == expected)?;
        if !matched {
            return Err(Error::Provider);
        }
        Ok(())
    }

    /// Query the target, e.g. before rendering a placement.
    ///
    /// # Errors
    ///
    /// Reject denial, an incompatible binding or an unreadable amount.
    pub fn read(&self, project: &Project, audit: &mut Option<Audit>) -> Result<Balance, Error> {
        let [read, _] = &self.definition.methods;
        self.check(read, audit)?;
        self.definition.balance(project, self.attempt.call.object)
    }

    /// Prepare an edit, e.g. `call.prepare(&project,update,&mut audit)?`.
    /// Only an authorized write can reach the payload codec.
    ///
    /// # Errors
    ///
    /// Reject denial, a stale head or incompatible data before preparation.
    pub fn prepare(
        self,
        project: &Project,
        update: Update,
        audit: &mut Option<Audit>,
    ) -> Result<Pending<'a, C>, Error> {
        let [_, write] = &self.definition.methods;
        self.check(write, audit)?;
        let edit = self
            .definition
            .edit(project, self.attempt.call.object, update)?;
        Ok(Pending {
            request: self,
            batch: Batch::new(vec![edit]),
        })
    }
}

/// Sealed request. A reader cannot swap the grant or change the proposed edit.
pub struct Pending<'a, C> {
    /// Retain the authenticated target until the final decision.
    request: Invocation<'a, C>,
    /// Preserve receipt identity on a retry.
    batch: Batch,
}

impl<C: MonotonicClock> Pending<'_, C> {
    /// Keep the receipt before publication, e.g. to reconcile a lost reply.
    #[must_use]
    pub const fn receipt(&self) -> Receipt { self.batch.receipt() }

    /// Recheck the grant at the publication boundary, e.g. after preview.
    /// A retry returns the recorded decision without replaying the handler.
    ///
    /// # Errors
    ///
    /// Report a stale revision, failed durable update or late denial.
    pub fn publish(
        &self,
        store: &mut LocalStore,
        audit: &mut Option<Audit>,
    ) -> Result<Decision, Error> {
        let [_, write] = &self.request.definition.methods;
        let mut result = Ok(());
        let decision = store.commit(&self.batch, || {
            result = self.request.check(write, audit);
            result.is_ok()
        })?;
        result?;
        Ok(decision)
    }
}
