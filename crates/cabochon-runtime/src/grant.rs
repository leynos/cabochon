//! Session-local grants with a single attenuating delegation step.

use std::{cell::Cell, rc::Rc, time::Instant};

use cabochon_enfilade::ProviderId;

use super::{Access, Call, Denial, SelectorId, Subject};

/// Policy supplied by the authenticated host or by an authorized delegator.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// Maximum access.
    pub access: Access,
    /// First instant when the grant is invalid.
    pub expires: Instant,
    /// Whether the subject can delegate once.
    pub delegable: bool,
}

/// An unforgeable in-process grant for one object and selector.
/// Rebinding the object replaces its binding, even for the same provider.
pub struct Grant {
    /// Object-specific registration scoped to this session.
    binding: Rc<ProviderId>,
    /// Intended authenticated principal.
    subject: Subject,
    /// One permitted selector on the bound object.
    selector: SelectorId,
    /// Authority ceiling.
    policy: Policy,
    /// Revocation shared with any direct children.
    revoked: Rc<Cell<bool>>,
    /// Parent revocation marker, present only for a delegated grant.
    parent: Option<Rc<Cell<bool>>>,
}

impl Grant {
    /// Bind a grant to an already resolved target.
    pub(super) fn issue(call: &Call, binding: &Rc<ProviderId>, policy: Policy) -> Self {
        Self {
            binding: Rc::clone(binding),
            subject: call.subject,
            selector: call.selector.clone(),
            policy,
            revoked: Rc::default(),
            parent: None,
        }
    }

    /// Invalidate this handle and any children, e.g. on withdrawal of consent.
    pub fn revoke(&self) { self.revoked.set(true); }

    /// Check holder, lifetime and revocation independently of selector metadata.
    fn active(&self, subject: Subject, now: Instant) -> Result<(), Denial> {
        if self.subject != subject {
            return Err(Denial::Scope);
        }
        if self.revoked.get() || self.parent.as_ref().is_some_and(|p| p.get()) {
            return Err(Denial::Revoked);
        }
        if now >= self.policy.expires {
            return Err(Denial::Expired);
        }
        Ok(())
    }

    /// Require the same live binding; equal provider names alone are insufficient.
    pub(super) fn check(
        &self,
        call: &Call,
        binding: &Rc<ProviderId>,
        now: Instant,
    ) -> Result<Access, Denial> {
        self.active(call.subject, now)?;
        if !Rc::ptr_eq(&self.binding, binding) || self.selector != call.selector {
            return Err(Denial::Scope);
        }
        Ok(self.policy.access)
    }

    /// Delegate within the parent scope. The caller already checked that the
    /// parent belongs to the current object binding and authenticated holder.
    pub(super) fn child(&self, subject: Subject, policy: Policy) -> Result<Self, Denial> {
        if !self.policy.delegable || policy.delegable {
            return Err(Denial::Delegation);
        }
        if policy.expires > self.policy.expires {
            return Err(Denial::Delegation);
        }
        if self.policy.access == Access::Read && policy.access == Access::Write {
            return Err(Denial::Delegation);
        }
        Ok(Self {
            binding: Rc::clone(&self.binding),
            subject,
            selector: self.selector.clone(),
            policy,
            revoked: Rc::default(),
            parent: Some(Rc::clone(&self.revoked)),
        })
    }
}
