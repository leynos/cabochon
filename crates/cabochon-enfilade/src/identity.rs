//! Opaque semantic tokens with a stable byte representation for adapters.

use nutype::nutype;
use the_newtype::Newtype;

/// The all-zero token is reserved for detecting uninitialized records.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("semantic token cannot be zero")]
pub struct ZeroToken;

/// Validated octets, preserved without numeric or ordering semantics.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TokenBytes([u8; 16]);

/// Semantic identity, independent of the current revision or any view.
#[derive(Clone, Copy, Debug, Eq, Hash, Newtype, PartialEq)]
pub struct ObjectId(TokenBytes);

/// Equality token for one immutable publication. Ordering requires ancestry.
#[derive(Clone, Copy, Debug, Eq, Hash, Newtype, PartialEq)]
pub struct Revision(TokenBytes);

impl From<TokenBytes> for ObjectId {
    fn from(value: TokenBytes) -> Self { Self(value) }
}

impl From<TokenBytes> for Revision {
    fn from(value: TokenBytes) -> Self { Self(value) }
}

impl AsRef<TokenBytes> for ObjectId {
    fn as_ref(&self) -> &TokenBytes { &self.0 }
}

impl AsRef<TokenBytes> for Revision {
    fn as_ref(&self) -> &TokenBytes { &self.0 }
}

/// Common adapter conversion for semantic tokens.
///
/// # Examples
///
/// ```
/// use cabochon_enfilade::{ObjectId, Token};
/// let bytes = [7; 16];
/// let id = ObjectId::from_bytes(bytes)?;
/// assert_eq!(id.to_bytes(), bytes, "identity changed on import");
/// # Ok::<(),cabochon_enfilade::ZeroToken>(())
/// ```
pub trait Token: Sized {
    /// Import the 16 original octets, as in [`Token`].
    ///
    /// # Errors
    ///
    /// Rejects an all-zero value.
    fn from_bytes(bytes: [u8; 16]) -> Result<Self, ZeroToken>;
    /// Export exactly the original octets, as in [`Token`].
    fn to_bytes(&self) -> [u8; 16];
}

impl<T> Token for T
where
    T: Newtype<Inner = TokenBytes> + From<TokenBytes> + AsRef<TokenBytes>,
{
    fn from_bytes(bytes: [u8; 16]) -> Result<Self, ZeroToken> {
        if bytes == [0; 16] {
            Err(ZeroToken)
        } else {
            Ok(Self::from(TokenBytes(bytes)))
        }
    }
    fn to_bytes(&self) -> [u8; 16] { self.as_ref().0 }
}

/// Check a provider or selector name. For example, `example.read` is valid
/// and `a/b` is a path and fails validation.
#[must_use]
pub fn is_registration_key(name: &str) -> bool {
    (1..=96).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// Stable registration key, e.g. `example.currency`.
#[nutype(validate(predicate=is_registration_key),derive(Clone, Debug, PartialEq, Eq, Hash, AsRef))]
pub struct ProviderId(String);
