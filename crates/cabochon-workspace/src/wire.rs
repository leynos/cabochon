//! Object envelopes and identifier conversion at the project boundary.
use cabochon_enfilade::{ObjectId, Payload, ProviderId, Revision, Token};
use cabochon_store::{Edit, Metadata, Project, fresh};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{Error, Result};

/// Stable external spelling of an opaque identifier.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct Key(pub ObjectId);

impl TryFrom<String> for Key {
    type Error = Error;
    fn try_from(s: String) -> Result<Self> { Ok(Self(parse(&s)?)) }
}
impl From<Key> for String {
    fn from(k: Key) -> Self { hex::encode(k.0.to_bytes()) }
}

/// Import raw service identifiers only at the wire boundary.
pub fn parse<T: Token>(s: &str) -> Result<T> {
    let mut bytes = [0; 16];
    hex::decode_to_slice(s, &mut bytes).map_err(|_| Error::Invalid)?;
    Ok(T::from_bytes(bytes)?)
}

/// History token for optimistic updates.
pub fn token(r: Revision) -> String { hex::encode(r.to_bytes()) }

/// Verify identity, contract and payload before handing data to a provider.
pub fn read<T: DeserializeOwned>(
    p: &Project,
    id: Key,
    revision: Revision,
    kind: &str,
) -> Result<T> {
    let record = p
        .record(revision)
        .filter(|r| r.object == id.0)
        .ok_or(Error::Missing)?;
    let payload = record.payload.as_ref().ok_or(Error::Missing)?;
    let meta = p.metadata(revision).ok_or(Error::Invalid)?;
    let contract = Metadata::new(1, kind.as_bytes(), vec![])?;
    if (payload.provider.as_ref(), meta.schema, meta.selectors)
        != (kind, contract.schema, contract.selectors)
    {
        return Err(Error::Invalid);
    }
    serde_json::from_slice(&payload.bytes).map_err(|_| Error::Invalid)
}

/// One validated provider publication. The caller owns the read set.
pub struct Body<'a, T> {
    /// Owner of the payload contract.
    pub provider: &'static str,
    /// Outgoing semantic references.
    pub links: Vec<ObjectId>,
    /// Validated body to encode.
    pub content: &'a T,
}
impl<T: Serialize> Body<'_, T> {
    /// Check the requested revision and prepare the replacement.
    pub fn edit(self, key: Key, parent: Option<Revision>) -> Result<Edit> {
        let bytes = serde_json::to_vec(self.content)
            .map_err(|_| Error::Invalid)?
            .into();
        let meta = Metadata::new(1, self.provider.as_bytes(), self.links)?;
        let next = fresh()?;
        if let Some(head) = parent {
            Ok(Edit::replace(key.0, head, next, (meta, bytes)))
        } else {
            let provider = ProviderId::try_new(self.provider).map_err(|_| Error::Invalid)?;
            Ok(Edit::create(key.0, next, Payload { provider, bytes }, meta))
        }
    }
}

/// Resolve a cursor only within the parent chain of the current head.
pub fn ancestor(p: &Project, head: Revision, token: &str) -> Result<Revision> {
    let previous: Revision = parse(token)?;
    let mut cursor = p.record(head).and_then(|r| r.parent);
    while let Some(ancestor) = cursor {
        if previous == ancestor {
            return Ok(ancestor);
        }
        cursor = p.record(ancestor).and_then(|r| r.parent);
    }
    Err(Error::History)
}
