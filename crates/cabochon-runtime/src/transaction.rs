//! Transaction liveness at dispatch. Only the trusted coordinator changes it.

use std::collections::{HashMap, hash_map::Entry};

use cabochon_enfilade::ObjectId;

use super::{Call, Denial, Subject, TransactionId};

/// Active ownership or a permanent retirement for this session.
#[derive(Default)]
pub(super) struct Transactions(HashMap<TransactionId, Option<(Subject, ObjectId)>>);

impl Transactions {
    /// Retired transaction identifiers must never revive a stale invocation.
    pub(super) fn begin(
        &mut self,
        id: TransactionId,
        subject: Subject,
        object: ObjectId,
    ) -> Result<(), Denial> {
        let Entry::Vacant(slot) = self.0.entry(id) else {
            return Err(Denial::ReusedTransaction);
        };
        slot.insert(Some((subject, object)));
        Ok(())
    }

    /// Retire a transaction on either commit or abort.
    pub(super) fn finish(&mut self, id: TransactionId) -> Result<(), Denial> {
        self.0
            .get_mut(&id)
            .ok_or(Denial::UnknownTransaction)?
            .take()
            .ok_or(Denial::InactiveTransaction)?;
        Ok(())
    }

    /// A transaction cannot stand in for a grant or change its subject.
    pub(super) fn check(&self, call: &Call) -> Result<(), Denial> {
        let id = call.transaction.ok_or(Denial::MissingTransaction)?;
        let owner = self
            .0
            .get(&id)
            .ok_or(Denial::UnknownTransaction)?
            .ok_or(Denial::InactiveTransaction)?;
        if owner != (call.subject, call.object) {
            return Err(Denial::Scope);
        }
        Ok(())
    }
}
