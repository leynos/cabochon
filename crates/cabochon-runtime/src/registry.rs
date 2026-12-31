//! Linked, validated selector metadata with deterministic discovery order.

use std::collections::{BTreeMap, HashMap};

use cabochon_enfilade::{ProviderId, is_registration_key};
use nutype::nutype;

/// Stable semantic method name, for example `amount.read`.
#[nutype(validate(predicate=is_registration_key),derive(Clone,Debug,Hash,PartialEq,Eq,PartialOrd,Ord,AsRef))]
pub struct SelectorId(String);

/// Access required by a declaration or supplied by policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    /// Read-only invocation.
    Read,
    /// Read and mutate within a transaction.
    Write,
}

/// Semantic kinds shared by authoring routes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// No value.
    Unit,
    /// Monetary quantity with a currency.
    Currency,
    /// Numeric quantity.
    Number,
    /// Text content.
    Text,
}

/// Immutable contribution discovered when the component is linked.
#[derive(Clone, Copy, Debug)]
pub struct Registration {
    /// Registered provider name.
    pub provider: &'static str,
    /// Method name within the provider.
    pub selector: &'static str,
    /// Required capability.
    pub access: Access,
    /// Declared argument kind.
    pub input: Kind,
    /// Declared result kind.
    pub result: Kind,
}

inventory::collect!(Registration);

/// Invalid metadata prevents the session from choosing an ambiguous route.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum RegistryError {
    /// A name failed the routing key grammar.
    #[error("invalid routing key")]
    InvalidKey,
    /// The same provider declared a selector twice.
    #[error("duplicate selector registration")]
    Duplicate,
}

/// Provider-local selector indices, ordered by selector for presentation.
pub struct Registry {
    /// Each name pair identifies exactly one declaration.
    providers: HashMap<ProviderId, BTreeMap<SelectorId, Registration>>,
}

impl Registry {
    /// Collect linked components, e.g. those submitted with `inventory::submit!`.
    ///
    /// # Errors
    ///
    /// Rejects invalid names and ambiguous routes.
    pub fn linked() -> Result<Self, RegistryError> {
        Self::from_entries(inventory::iter::<Registration>.into_iter().copied())
    }

    /// Index a supplied collection. An empty iterator yields an empty registry.
    ///
    /// # Errors
    ///
    /// Returns [`RegistryError`] on the first invalid or duplicate entry.
    pub fn from_entries(
        entries: impl IntoIterator<Item = Registration>,
    ) -> Result<Self, RegistryError> {
        let mut providers: HashMap<_, BTreeMap<_, _>> = HashMap::new();
        for entry in entries {
            let provider =
                ProviderId::try_new(entry.provider).map_err(|_| RegistryError::InvalidKey)?;
            let selector =
                SelectorId::try_new(entry.selector).map_err(|_| RegistryError::InvalidKey)?;
            if providers
                .entry(provider)
                .or_default()
                .insert(selector, entry)
                .is_some()
            {
                return Err(RegistryError::Duplicate);
            }
        }
        Ok(Self { providers })
    }

    /// Fetch the declarations belonging to the trusted target binding.
    pub(super) fn methods(
        &self,
        provider: &ProviderId,
    ) -> Option<&BTreeMap<SelectorId, Registration>> {
        self.providers.get(provider)
    }
}
