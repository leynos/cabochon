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

/// A validated method owned by the registry after the source is released.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Declaration {
    /// Owner of the method implementation.
    pub provider: ProviderId,
    /// Name within that provider.
    pub selector: SelectorId,
    /// Required authority.
    pub access: Access,
    /// Declared argument kind.
    pub input: Kind,
    /// Declared result kind.
    pub result: Kind,
}

impl TryFrom<Registration> for Declaration {
    type Error = RegistryError;

    fn try_from(entry: Registration) -> Result<Self, Self::Error> {
        Ok(Self {
            provider: ProviderId::try_new(entry.provider).map_err(|_| RegistryError::InvalidKey)?,
            selector: SelectorId::try_new(entry.selector).map_err(|_| RegistryError::InvalidKey)?,
            access: entry.access,
            input: entry.input,
            result: entry.result,
        })
    }
}

/// Provider-local selector indices, ordered by selector for presentation.
pub struct Registry {
    /// Each name pair identifies exactly one declaration.
    providers: HashMap<ProviderId, BTreeMap<SelectorId, Declaration>>,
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
        Self::index(entries.into_iter().map(Declaration::try_from))
    }

    /// Index validated methods, e.g. loaded from a compact declaration.
    ///
    /// # Errors
    ///
    /// Reject a repeated selector within one provider.
    pub fn from_declarations(
        entries: impl IntoIterator<Item = Declaration>,
    ) -> Result<Self, RegistryError> {
        Self::index(entries.into_iter().map(Ok))
    }

    /// Apply one collision policy to both authoring routes.
    fn index(
        entries: impl Iterator<Item = Result<Declaration, RegistryError>>,
    ) -> Result<Self, RegistryError> {
        let mut providers: HashMap<_, BTreeMap<_, _>> = HashMap::new();
        for candidate in entries {
            let entry = candidate?;
            if providers
                .entry(entry.provider.clone())
                .or_default()
                .insert(entry.selector.clone(), entry)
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
    ) -> Option<&BTreeMap<SelectorId, Declaration>> {
        self.providers.get(provider)
    }
}
