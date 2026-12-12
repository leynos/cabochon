//! Version one uses newline-delimited transactions and immutable blob keys.
//! Preserve imported lines verbatim so even unrecognized numeric fields survive.
use std::{collections::HashMap, num::NonZeroU32, sync::Arc};

use base64::{Engine, engine::general_purpose::STANDARD};
use cabochon_enfilade::{Change, Mutation, ObjectId, Payload, ProviderId, Revision, Token};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{Batch, Edit, Metadata, Receipt, StoreError};

/// Hash portable bytes, never memory layouts.
pub(super) fn checksum(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }

/// Use UUIDs as a portable spelling of opaque tokens.
fn id(token: &impl Token) -> Uuid { Uuid::from_bytes(token.to_bytes()) }

/// Versioned transaction header and separate opaque payload store.
#[derive(Serialize, Deserialize)]
struct Line {
    /// Independent of the provider schema.
    version: u8,
    /// Stable request identity.
    transaction: Uuid,
    /// Read dependencies.
    reads: Vec<(Uuid, Uuid)>,
    /// All writes published together.
    envelopes: Vec<Envelope>,
    /// Content, addressed by immutable revision.
    payloads: Vec<(Uuid, String)>,
}

/// Metadata for a single revision.
#[derive(Serialize, Deserialize)]
struct Envelope {
    /// Stable semantic identity.
    object: Uuid,
    /// New immutable publication.
    revision: Uuid,
    /// Transition from the expected parent.
    operation: Operation,
}

/// Live edits carry the latest structured metadata. Historical transitions
/// name their source or expected parent and cannot smuggle replacement bytes.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    /// Type identity is immutable after the first publication.
    Create(String, Descriptor),
    /// Replace live bytes while preserving provider.
    Replace(Uuid, Descriptor),
    /// Tombstone.
    Delete(Uuid),
    /// Undo or explicit restoration.
    Restore(Uuid, Uuid),
}

/// Payload pointer and non-authoritative semantic information.
#[derive(Serialize, Deserialize)]
struct Descriptor {
    /// Positive provider version.
    schema: NonZeroU32,
    /// Contract fingerprint.
    selectors: [u8; 32],
    /// Ordered references.
    links: Vec<Uuid>,
    /// Must match the envelope revision.
    location: Uuid,
    /// Integrity check for the decoded bytes.
    checksum: [u8; 32],
}

impl Envelope {
    /// Separate the content from the metadata at the format boundary.
    fn from_edit(edit: &Edit, payloads: &mut Vec<(Uuid, String)>) -> Result<Self, StoreError> {
        let Change {
            object,
            revision,
            mutation,
        } = &edit.change;
        let location = id(revision);
        let mut descriptor = |bytes: &[u8]| -> Result<Descriptor, StoreError> {
            let meta = edit.meta.as_ref().ok_or(StoreError::Metadata)?;
            payloads.push((location, STANDARD.encode(bytes)));
            Ok(Descriptor {
                schema: meta.schema,
                selectors: meta.selectors,
                links: meta.links.iter().map(id).collect(),
                location,
                checksum: checksum(bytes),
            })
        };
        let operation = match mutation {
            Mutation::Create(p) => {
                Operation::Create(p.provider.as_ref().to_owned(), descriptor(&p.bytes)?)
            }
            Mutation::Replace { expected, bytes } => {
                Operation::Replace(id(expected), descriptor(bytes)?)
            }
            Mutation::Delete { expected } => Operation::Delete(id(expected)),
            Mutation::Restore { expected, source } => Operation::Restore(id(expected), id(source)),
        };
        Ok(Self {
            object: id(object),
            revision: location,
            operation,
        })
    }

    /// Reuse the domain transition on import, including deletion and undo.
    fn edit(self, blobs: &mut HashMap<Uuid, String>) -> Result<Edit, StoreError> {
        let object = object(self.object)?;
        let token = revision(self.revision)?;
        match self.operation {
            Operation::Create(name, descriptor) => {
                let provider = ProviderId::try_new(name).map_err(|_| StoreError::Metadata)?;
                let (metadata, bytes) = descriptor.content(self.revision, blobs)?;
                Ok(Edit::create(
                    object,
                    token,
                    Payload { provider, bytes },
                    metadata,
                ))
            }
            Operation::Replace(parent, d) => Ok(Edit::replace(
                object,
                revision(parent)?,
                token,
                d.content(self.revision, blobs)?,
            )),
            Operation::Delete(parent) => Ok(Edit::delete(object, revision(parent)?, token)),
            Operation::Restore(parent, source) => Ok(Edit::restore(
                object,
                revision(parent)?,
                token,
                revision(source)?,
            )),
        }
    }
}

/// Reject reserved object identities.
fn object(value: Uuid) -> Result<ObjectId, StoreError> {
    ObjectId::from_bytes(value.into_bytes()).map_err(|_| StoreError::Metadata)
}
/// Reject reserved revision identities.
fn revision(value: Uuid) -> Result<Revision, StoreError> {
    Revision::from_bytes(value.into_bytes()).map_err(|_| StoreError::Metadata)
}

impl Descriptor {
    /// Consume each payload once. A dangling key cannot substitute another blob.
    fn content(
        self,
        location: Uuid,
        blobs: &mut HashMap<Uuid, String>,
    ) -> Result<(Metadata, Arc<[u8]>), StoreError> {
        if location != self.location {
            return Err(StoreError::Metadata);
        }
        let raw = blobs.remove(&location).ok_or(StoreError::Metadata)?;
        let bytes = STANDARD.decode(raw).map_err(|_| StoreError::Metadata)?;
        if checksum(&bytes) != self.checksum {
            return Err(StoreError::Metadata);
        }
        let links = self
            .links
            .into_iter()
            .map(object)
            .collect::<Result<_, _>>()?;
        Ok((
            Metadata {
                schema: self.schema,
                selectors: self.selectors,
                links,
            },
            bytes.into(),
        ))
    }
}

/// Emit one compact JSON line per complete transaction.
pub(super) fn encode(batch: &Batch) -> Result<Vec<u8>, StoreError> {
    batch.validate()?;
    let mut payloads = vec![];
    let envelopes = batch
        .edits
        .iter()
        .map(|e| Envelope::from_edit(e, &mut payloads))
        .collect::<Result<_, _>>()?;
    let reads = batch.reads.iter().map(|(o, r)| (id(o), id(r))).collect();
    let data = Line {
        version: 1,
        transaction: batch.receipt.0,
        reads,
        envelopes,
        payloads,
    };
    let mut line = serde_json::to_vec(&data).map_err(|_| StoreError::Format)?;
    line.push(b'\n');
    Ok(line)
}

/// Keep deserialization locations bounded and omit provider data.
pub(super) fn decode(line: &[u8], record: usize) -> Result<Batch, StoreError> {
    let mut decoder = serde_json::Deserializer::from_slice(line);
    let data: Line =
        serde_path_to_error::deserialize(&mut decoder).map_err(|e| StoreError::Invalid {
            record,
            field: e.path().to_string().chars().take(96).collect(),
        })?;
    decoder.end().map_err(|_| StoreError::Format)?;
    if data.version != 1 || data.transaction.is_nil() {
        return Err(StoreError::Format);
    }
    let count = data.payloads.len();
    let mut blobs: HashMap<_, _> = data.payloads.into_iter().collect();
    if blobs.len() != count {
        return Err(StoreError::Metadata);
    }
    let edits = data
        .envelopes
        .into_iter()
        .map(|e| e.edit(&mut blobs))
        .collect::<Result<_, _>>()?;
    if !blobs.is_empty() {
        return Err(StoreError::Metadata);
    }
    let reads = data
        .reads
        .into_iter()
        .map(|(o, r)| Ok((object(o)?, revision(r)?)))
        .collect::<Result<_, StoreError>>()?;
    Ok(Batch {
        receipt: Receipt(data.transaction),
        edits,
        reads,
    })
}

#[cfg(test)]
mod tests {
    //! Probe malformed read sets on the wire.
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use crate::{Batch, Edit, StoreError, fresh, wire};
    type Failure = Box<dyn std::error::Error>;
    #[rstest]

    fn invalid_read() -> Result<(), Failure> {
        let batch = Batch::new(vec![Edit::delete(fresh()?, fresh()?, fresh()?)])
            .requiring(fresh()?, fresh()?);
        let mut line: serde_json::Value = serde_json::from_slice(&wire::encode(&batch)?)?;
        *line.pointer_mut("/reads/0/1").ok_or("read token")? =
            serde_json::json!("00000000-0000-0000-0000-000000000000");
        assert_eq!(
            matches!(
                wire::decode(&serde_json::to_vec(&line)?, 1),
                Err(StoreError::Metadata)
            ),
            true,
            "nil read"
        );
        Ok(())
    }
}
