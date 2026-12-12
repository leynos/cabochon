//! Explicit per-operation authority for the local currency exercise.
use std::{num::NonZeroU64, time::Duration};

use cabochon_currency::{Balance, Definition, Invocation, Parent, Update};
use cabochon_runtime::{
    Access,
    Attempt,
    Broker,
    Call,
    Denial,
    Grant,
    Policy,
    Registry,
    Subject,
    TransactionId,
};
use cabochon_store::{LocalStore, Project};
use monotony::{MonotonicClock, StdMonotonicClock};

use crate::{DeskError, placement::source};

/// A fresh session prevents grants surviving a provider change.
pub(crate) struct Route<'a> {
    /// Installed definition is the only possible handler.
    definition: &'a Definition,
    /// Session-local capability scope.
    broker: Broker<StdMonotonicClock>,
    /// Authority covers only this selector and object.
    grant: Grant,
    /// Actual operation, including the active transaction for a write.
    call: Call,
}

impl<'a> Route<'a> {
    /// Bind only the selected role for the requested operation.
    pub fn new(
        definition: &'a Definition,
        access: Access,
        read_only: bool,
    ) -> Result<Self, DeskError> {
        let [read, write] = definition.declarations();
        let registry = Registry::from_declarations([read.clone(), write.clone()])?;
        let clock = StdMonotonicClock;
        let policy = Policy {
            access: if read_only { Access::Read } else { access },
            delegable: false,
            expires: clock.now() + Duration::from_secs(30),
        };
        let mut broker = Broker::new(registry, clock);
        let object = source()?;
        broker.bind(object, read.provider);
        let subject = Subject::new(NonZeroU64::MIN);
        let mut call = Call {
            subject,
            object,
            selector: read.selector,
            transaction: None,
        };
        if access == Access::Write {
            let id = TransactionId::new(NonZeroU64::MIN);
            broker.begin(id, subject, object)?;
            call.transaction = Some(id);
            call.selector = write.selector;
        }
        let grant = broker.issue(&call, policy)?;
        Ok(Self {
            definition,
            broker,
            grant,
            call,
        })
    }

    /// The broker validates the same attempt again after durable preparation.
    const fn invocation(&self) -> Invocation<'_, StdMonotonicClock> {
        Invocation {
            broker: &self.broker,
            definition: self.definition,
            attempt: Attempt {
                call: &self.call,
                grant: Some(&self.grant),
            },
        }
    }

    /// Inspect the current amount through the provider.
    pub fn read(&self, project: &Project) -> Result<Balance, DeskError> {
        Ok(self.invocation().read(project, &mut None)?)
    }

    /// Open one local transaction for exactly one write.
    pub fn change(
        mut self,
        store: &mut LocalStore,
        parent: Parent,
        balance: Balance,
    ) -> Result<(), DeskError> {
        let snapshot = store.snapshot()?;
        let request =
            self.invocation()
                .prepare(&snapshot, Update { parent, balance }, &mut None)?;
        let result = request.publish(store, &mut None);
        self.broker
            .finish(self.call.transaction.ok_or(Denial::MissingTransaction)?)?;
        crate::project::confirmed(result?)
    }

    /// Selector discovery conveys metadata only.
    pub fn selectors(&self) -> std::collections::BTreeMap<&'static str, String> {
        self.broker
            .discover(self.call.object)
            .into_iter()
            .map(|m| {
                let role = match m.access {
                    Access::Read => "read",
                    Access::Write => "write",
                };
                (
                    role,
                    format!(
                        "{} {:?} {:?} -> {:?}",
                        m.selector.as_ref(),
                        m.access,
                        m.input,
                        m.result
                    ),
                )
            })
            .collect()
    }
}
