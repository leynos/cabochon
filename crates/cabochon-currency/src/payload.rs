//! Keep unknown provider fields as raw JSON through minor-unit edits.
use std::collections::BTreeMap;

use cabochon_enfilade::{ObjectId, Payload, Revision};
use cabochon_store::{Edit, Metadata, Project};
use serde_json::value::RawValue;

use super::{Definition, Error, Minor};

/// Limit parsing, inspection and edits to a small scalar record.
const LIMIT: usize = 65536;

/// A snapshot query never implies permission to write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Balance {
    /// Publication from which the amount was read.
    pub revision: Revision,
    /// Base denomination in hundredths.
    pub amount: Minor,
}

/// Expected state for a new publication.
pub enum Parent {
    /// Create with an opaque extension, e.g. an older provider's metadata.
    Create(Vec<u8>),
    /// Require this current revision.
    Replace(Revision),
}

/// A proposed head and the exact state on which it depends.
pub struct Update {
    /// Compare before replacement, or create only when absent.
    pub parent: Parent,
    /// Fresh revision and amount.
    pub balance: Balance,
}

/// Keep one known field per key and preserve the original extension values.
type Fields = BTreeMap<String, Box<RawValue>>;

/// Bound output before rendering or allocating a transaction.
fn encode(fields: &Fields) -> Result<Vec<u8>, Error> {
    let data = serde_json::to_vec(fields).map_err(malformed)?;
    if data.len() > LIMIT {
        return Err(Error::Malformed);
    }
    Ok(data)
}

/// A scalar payload is a JSON object with one base code and one amount.
#[derive(serde::Deserialize)]
struct Known {
    /// A write must never silently change currency.
    base: String,
    /// A floating-point major unit is not an integer amount.
    minor: i64,
}

impl Definition {
    /// Versioned method roles fix signatures independently of presentation.
    fn metadata(&self) -> Result<Metadata, Error> {
        let [read, write] = &self.methods;
        let contract = format!(
            "currency-v1 {} {} {} {}",
            read.provider.as_ref(),
            self.base.as_ref(),
            read.selector.as_ref(),
            write.selector.as_ref()
        );
        Ok(Metadata::new(1, contract.as_bytes(), vec![])?)
    }

    /// Reject a missing object, tombstone, rebound provider or stale binding.
    fn current<'a>(
        &self,
        project: &'a Project,
        id: ObjectId,
    ) -> Result<(Balance, &'a [u8]), Error> {
        let revision = project.head(id).ok_or(Error::Missing)?;
        let payload = project
            .record(revision)
            .and_then(|r| r.payload.as_ref())
            .ok_or(Error::Missing)?;
        let [read, _] = &self.methods;
        if payload.provider != read.provider
            || project.metadata(revision) != Some(&self.metadata()?)
        {
            return Err(Error::Provider);
        }
        if payload.bytes.len() > LIMIT {
            return Err(Error::Malformed);
        }
        let known: Known = serde_json::from_slice(&payload.bytes).map_err(malformed)?;
        if known.base != self.base.as_ref() {
            return Err(Error::Malformed);
        }
        Ok((
            Balance {
                revision,
                amount: Minor(known.minor),
            },
            &payload.bytes,
        ))
    }

    /// Return the value from a single authorized query.
    pub(super) fn balance(&self, project: &Project, id: ObjectId) -> Result<Balance, Error> {
        Ok(self.current(project, id)?.0)
    }

    /// Change only the amount and preserve the earlier revision.
    pub(super) fn edit(
        &self,
        project: &Project,
        id: ObjectId,
        proposal: Update,
    ) -> Result<Edit, Error> {
        let Update {
            parent,
            balance: update,
        } = proposal;
        let raw = |n: i64| serde_json::value::to_raw_value(&n).map_err(malformed);
        let meta = self.metadata()?;
        match parent {
            Parent::Create(extension) => {
                if extension.len() > LIMIT {
                    return Err(Error::Malformed);
                }
                let [read, _] = &self.methods;
                let fields = Fields::from([
                    (
                        "base".into(),
                        serde_json::value::to_raw_value(self.base.as_ref()).map_err(malformed)?,
                    ),
                    ("minor".into(), raw(update.amount.0)?),
                    (
                        "extension".into(),
                        serde_json::value::to_raw_value(&extension).map_err(malformed)?,
                    ),
                ]);
                let payload = Payload {
                    provider: read.provider.clone(),
                    bytes: encode(&fields)?.into(),
                };
                Ok(Edit::create(id, update.revision, payload, meta))
            }
            Parent::Replace(expected) => {
                let (current, bytes) = self.current(project, id)?;
                if current.revision != expected {
                    return Err(Error::Conflict);
                }
                let mut fields: Fields = serde_json::from_slice(bytes).map_err(malformed)?;
                fields.insert("minor".into(), raw(update.amount.0)?);
                Ok(Edit::replace(
                    id,
                    expected,
                    update.revision,
                    (meta, encode(&fields)?.into()),
                ))
            }
        }
    }
}

/// Avoid copying field contents or arbitrary provider data into diagnostics.
fn malformed(_: serde_json::Error) -> Error { Error::Malformed }
