//! Direct and compact currency bindings with exact minor-unit projections.
//!
//! ```
//! use cabochon_currency::{Definition, Minor};
//! let definition = Definition::parse(include_str!("../currency.selectors"))?;
//! assert_eq!(
//!     definition.format("euro", Minor(1250))?,
//!     "EUR 15.00",
//!     "wrong presentation"
//! );
//! # Ok::<(),cabochon_currency::CurrencyError>(())
//! ```

use std::{collections::BTreeMap, num::NonZeroU32};

use cabochon_enfilade::{ProviderId, is_registration_key};
use cabochon_runtime::{Access, Declaration, Kind, SelectorId};
use nutype::nutype;

mod invocation;
mod payload;
mod scene;
mod syntax;
#[cfg(test)]
mod tests;
use CurrencyError as Error;
pub use invocation::{Invocation, Pending};
pub use payload::{Balance, Parent, Update};

/// A bounded diagnostic without submitted source or payload data.
#[derive(Debug, thiserror::Error)]
pub enum CurrencyError {
    /// Denied by the session before dispatch or publication.
    #[error(transparent)]
    Denied(#[from] cabochon_runtime::Denial),
    /// Durable storage or envelope rejection.
    #[error(transparent)]
    Storage(#[from] cabochon_store::StoreError),
    /// Missing object or tombstone.
    #[error("restore the missing currency object")]
    Missing,
    /// The descriptor, binding or stored contract no longer matches.
    #[error("load the matching currency provider")]
    Provider,
    /// Unknown or malformed scalar representation.
    #[error("check the stored amount and base code")]
    Malformed,
    /// Optimistic update based on a stale revision.
    #[error("reload the latest amount before editing")]
    Conflict,
    /// First invalid byte, or the end of a truncated declaration.
    #[error("invalid currency declaration at byte {0}")]
    Syntax(usize),
    /// Invalid name, rate or duplicate contribution.
    #[error("check provider, selectors and presentation names and rates")]
    InvalidDefinition,
    /// Conversion is not representable as a whole minor unit.
    #[error("rate requires rounding or a smaller amount")]
    Conversion,
    /// The selected view is not installed.
    #[error("choose an available currency presentation")]
    MissingView,
}

/// A three-letter monetary denomination.
#[nutype(validate(predicate=valid_code),derive(Clone,Debug,Eq,PartialEq,AsRef))]
pub struct Code(String);

/// Version one supports denominations with two decimal places.
fn valid_code(value: &str) -> bool {
    value.len() == 3 && value.bytes().all(|b| b.is_ascii_uppercase())
}

/// Signed hundredths of the declared denomination, e.g. 1250 for GBP 12.50.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Minor(pub i64);

/// A named view with a fixed positive rational exchange rate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Presentation {
    /// Stable key used in document placements.
    name: String,
    /// Display denomination.
    code: Code,
    /// Multiplier before division.
    numerator: NonZeroU32,
    /// Divisor for exact conversion.
    denominator: NonZeroU32,
}

impl Presentation {
    /// Define a view, e.g. `Presentation::new("euro","EUR",6,5)?`.
    ///
    /// # Errors
    ///
    /// Refuse invalid names, codes and zero rates.
    pub fn new(name: &str, code: &str, n: u32, d: u32) -> Result<Self, Error> {
        if !is_registration_key(name) {
            return Err(Error::InvalidDefinition);
        }
        Ok(Self {
            name: name.to_owned(),
            code: Code::try_new(code).map_err(|_| Error::InvalidDefinition)?,
            numerator: NonZeroU32::new(n).ok_or(Error::InvalidDefinition)?,
            denominator: NonZeroU32::new(d).ok_or(Error::InvalidDefinition)?,
        })
    }

    /// Widen first. A signed 64-bit value times a positive 32-bit numerator
    /// fits even for the most negative amount.
    fn convert(&self, amount: Minor) -> Result<Minor, Error> {
        let product = i128::from(amount.0) * i128::from(self.numerator.get());
        let d = i128::from(self.denominator.get());
        let result = product.checked_div(d).ok_or(Error::Conversion)?;
        if result * d != product {
            return Err(Error::Conversion);
        }
        Ok(Minor(i64::try_from(result).map_err(|_| Error::Conversion)?))
    }
}

/// Validated registration and view definitions. No grants are stored here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Definition {
    /// Base currency used for all edits.
    base: Code,
    /// Typed read and write roles in that order.
    methods: [Declaration; 2],
    /// Names remain stable when display order changes.
    views: BTreeMap<String, Presentation>,
}

impl Definition {
    /// Register native bindings, for example the names in `currency.selectors`.
    ///
    /// # Errors
    ///
    /// Refuse duplicate names, missing views or invalid registration keys.
    pub fn new(
        provider: &str,
        base: &str,
        roles: (&str, &str),
        views: Vec<Presentation>,
    ) -> Result<Self, Error> {
        if roles.0 == roles.1 || !(1..=32).contains(&views.len()) {
            return Err(Error::InvalidDefinition);
        }
        let declaration = |selector: &str, access, input, result| -> Result<Declaration, Error> {
            Ok(Declaration {
                provider: ProviderId::try_new(provider).map_err(|_| Error::InvalidDefinition)?,
                selector: SelectorId::try_new(selector).map_err(|_| Error::InvalidDefinition)?,
                access,
                input,
                result,
            })
        };
        let methods = [
            declaration(roles.0, Access::Read, Kind::Unit, Kind::Currency)?,
            declaration(roles.1, Access::Write, Kind::Currency, Kind::Unit)?,
        ];
        let mut named = BTreeMap::new();
        for view in views {
            if named.insert(view.name.clone(), view).is_some() {
                return Err(Error::InvalidDefinition);
            }
        }
        Ok(Self {
            base: Code::try_new(base).map_err(|_| Error::InvalidDefinition)?,
            methods,
            views: named,
        })
    }

    /// Read a compact provider, as in the crate example.
    ///
    /// # Errors
    ///
    /// Reject more than 4096 bytes, malformed syntax or invalid bindings.
    pub fn parse(source: &str) -> Result<Self, Error> { syntax::parse(source) }

    /// List available placement keys, e.g. `euro` and `sterling`.
    pub fn views(&self) -> impl Iterator<Item = &str> { self.views.keys().map(String::as_str) }

    /// Install both declarations with `Registry::from_declarations`.
    #[must_use]
    pub fn declarations(&self) -> [Declaration; 2] { self.methods.clone() }

    /// Display a signed amount as in the crate example.
    ///
    /// # Errors
    ///
    /// Refuse missing views, overflow and fractional minor units.
    pub fn format(&self, name: &str, amount: Minor) -> Result<String, Error> {
        let view = self.views.get(name).ok_or(Error::MissingView)?;
        let Minor(value) = view.convert(amount)?;
        let magnitude = value.unsigned_abs();
        let major = magnitude.checked_div(100).ok_or(Error::Conversion)?;
        let minor = magnitude.checked_rem(100).ok_or(Error::Conversion)?;
        let sign = if value < 0 { "-" } else { "" };
        Ok(format!("{} {sign}{major}.{minor:02}", view.code.as_ref()))
    }
}
