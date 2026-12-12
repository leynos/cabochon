//! Host-independent discovery, capability decisions and dispatch.

use std::{collections::HashMap, rc::Rc};

use cabochon_enfilade::{ObjectId, ProviderId};
use monotony::MonotonicClock;
mod grant;
mod registry;
#[expect(
    clippy::expl_impl_clone_on_copy,
    reason = "newt-hype generates both implementations for its generic session wrappers"
)]
mod session;
mod transaction;
pub use grant::{Grant, Policy};
pub use registry::{
    Access,
    Declaration,
    Kind,
    Registration,
    Registry,
    RegistryError,
    SelectorId,
    SelectorIdError,
};
pub use session::{Subject, TransactionId};
use transaction::Transactions;

/// Trusted host identity and requested route. Arguments stay with the caller.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Call {
    /// Authenticated session principal.
    pub subject: Subject,
    /// Target resolved by Enfilade.
    pub object: ObjectId,
    /// Applicable method name.
    pub selector: SelectorId,
    /// Coordinator token, mandatory for mutation.
    pub transaction: Option<TransactionId>,
}

/// A route and the optional authority presented for it.
#[derive(Clone, Copy)]
pub struct Attempt<'a> {
    /// Requested route.
    pub call: &'a Call,
    /// Handle supplied independently of discovery.
    pub grant: Option<&'a Grant>,
}

/// Bounded dispatch decisions with no content, paths or grant material.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum Denial {
    /// No linked method for the current binding.
    #[error("selector unavailable")]
    Unavailable,
    /// Discovery supplied no grant.
    #[error("grant required")]
    MissingGrant,
    /// Wrong object, principal, binding or selector.
    #[error("scope mismatch")]
    Scope,
    /// The parent or this grant has been revoked.
    #[error("grant revoked")]
    Revoked,
    /// The authority interval has ended.
    #[error("grant expired")]
    Expired,
    /// The selector requires mutation access.
    #[error("read-only authority")]
    ReadOnly,
    /// The proposed delegation exceeds the parent.
    #[error("delegation denied")]
    Delegation,
    /// Mutations cannot run without a transaction.
    #[error("transaction required")]
    MissingTransaction,
    /// Transaction identifier absent from this session.
    #[error("unknown transaction")]
    UnknownTransaction,
    /// Transaction already ended.
    #[error("inactive transaction")]
    InactiveTransaction,
    /// An existing transaction identifier cannot be issued again.
    #[error("transaction identifier reused")]
    ReusedTransaction,
}

/// Decision to retain at the session audit boundary before returning to a client.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Audit {
    /// Subject, target, method and optional transaction.
    pub call: Call,
    /// Resolved provider when one exists.
    pub provider: Option<ProviderId>,
    /// Authorization result independent of any subsequent provider error.
    pub decision: Result<(), Denial>,
}

/// Trusted, single-threaded session owner. Never expose this value to providers.
///
/// # Examples
///
/// ```
/// use cabochon_enfilade::{ObjectId, Token};
/// use cabochon_runtime::{Broker, Registry};
/// use monotony::StdMonotonicClock;
/// let broker = Broker::new(Registry::linked()?, StdMonotonicClock);
/// let object = ObjectId::from_bytes([1; 16])?;
/// assert!(
///     broker.discover(object).is_empty(),
///     "unbound object exposed a tool"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Broker<C> {
    /// Static declarations independent of availability.
    registry: Registry,
    /// Distinct allocation per live object registration.
    bindings: HashMap<ObjectId, Rc<ProviderId>>,
    /// Time source shared by issuance, delegation and invocation.
    clock: C,
    /// Session-scoped coordinator registrations.
    transactions: Transactions,
}

impl<C: MonotonicClock> Broker<C> {
    /// Start with no bindings or transactions, as in [`Broker`].
    pub fn new(registry: Registry, clock: C) -> Self {
        Self {
            registry,
            bindings: HashMap::new(),
            clock,
            transactions: Transactions::default(),
        }
    }

    /// Attach a resolved provider. Reattachment invalidates prior grants.
    pub fn bind(&mut self, object: ObjectId, provider: ProviderId) {
        self.bindings.insert(object, Rc::new(provider));
    }

    /// Drop the live route, e.g. when its provider is removed.
    pub fn unbind(&mut self, object: ObjectId) { self.bindings.remove(&object); }

    /// Return declarations in selector order, as in [`Broker`].
    #[tracing::instrument(skip_all)]
    #[must_use]
    pub fn discover(&self, object: ObjectId) -> Vec<&Declaration> {
        self.bindings
            .get(&object)
            .and_then(|p| self.registry.methods(p))
            .into_iter()
            .flat_map(|m| m.values())
            .collect()
    }

    /// Look up the method on the current target without trusting the caller's
    /// description of its mutability.
    fn resolve(&self, call: &Call) -> Result<(&Rc<ProviderId>, &Declaration), Denial> {
        let binding = self.bindings.get(&call.object).ok_or(Denial::Unavailable)?;
        let method = self
            .registry
            .methods(binding)
            .and_then(|m| m.get(&call.selector))
            .ok_or(Denial::Unavailable)?;
        Ok((binding, method))
    }

    /// Issue only on a trusted policy decision, for example after explicit consent.
    ///
    /// # Errors
    ///
    /// Rejects unresolved or already expired scopes.
    pub fn issue(&self, call: &Call, policy: Policy) -> Result<Grant, Denial> {
        let (binding, _) = self.resolve(call)?;
        if self.clock.now() >= policy.expires {
            return Err(Denial::Expired);
        }
        Ok(Grant::issue(call, binding, policy))
    }

    /// Transfer a narrower grant once, e.g. for a read-only preview.
    ///
    /// # Errors
    ///
    /// Rejects dead parents, foreign holders, escalation and expired children.
    pub fn delegate(
        &self,
        attempt: Attempt<'_>,
        recipient: Subject,
        policy: Policy,
    ) -> Result<Grant, Denial> {
        let holder = attempt.call;
        let (binding, _) = self.resolve(holder)?;
        let parent = attempt.grant.ok_or(Denial::MissingGrant)?;
        let now = self.clock.now();
        parent.check(holder, binding, now)?;
        if now >= policy.expires {
            return Err(Denial::Expired);
        }
        parent.child(recipient, policy)
    }

    /// Register one active transaction for an authenticated subject and target.
    ///
    /// # Errors
    ///
    /// Reusing an identifier, even after abort, fails.
    pub fn begin(
        &mut self,
        id: TransactionId,
        subject: Subject,
        object: ObjectId,
    ) -> Result<(), Denial> {
        self.transactions.begin(id, subject, object)
    }

    /// End a transaction, for example after abort.
    ///
    /// # Errors
    ///
    /// Rejects unknown and inactive identifiers.
    pub fn finish(&mut self, id: TransactionId) -> Result<(), Denial> {
        self.transactions.finish(id)
    }

    /// Resolve before checking grants and check transactions last to keep
    /// transaction state private from unauthorized callers.
    fn authorize(&self, call: &Call, grant: Option<&Grant>) -> Result<&Declaration, Denial> {
        let (binding, method) = self.resolve(call)?;
        let access = grant
            .ok_or(Denial::MissingGrant)?
            .check(call, binding, self.clock.now())?;
        if method.access == Access::Write && access == Access::Read {
            return Err(Denial::ReadOnly);
        }
        if method.access == Access::Write || call.transaction.is_some() {
            self.transactions.check(call)?;
        }
        Ok(method)
    }

    /// Record a decision and dispatch only an authorized call. The caller
    /// owns one audit slot per request and persists it at the session boundary.
    ///
    /// # Errors
    ///
    /// On denial the callback never runs. Provider errors remain in its result.
    #[tracing::instrument(skip_all)]
    pub fn dispatch<R>(
        &self,
        attempt: Attempt<'_>,
        audit: &mut Option<Audit>,
        invoke: impl FnOnce(&Declaration) -> R,
    ) -> Result<R, Denial> {
        let Attempt { call, grant } = attempt;
        let decision = self.authorize(call, grant);
        *audit = Some(Audit {
            call: call.clone(),
            provider: self.bindings.get(&call.object).map(|p| p.as_ref().clone()),
            decision: decision.map(|_| ()),
        });
        decision.map(invoke)
    }
}
