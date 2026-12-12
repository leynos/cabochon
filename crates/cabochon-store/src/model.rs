//! Build one publication without granting authority to its recipients.

use std::{collections::HashMap, num::NonZeroU32, sync::Arc};

use bytebudget::{ByteBudget, ByteCount};
use cabochon_enfilade::{
    Change,
    HistoryError,
    Mutation,
    ObjectId,
    Payload,
    Revision,
    Token,
    ZeroToken,
};
use uuid::Uuid;

use crate::{StoreError, wire};

/// Allocate a fresh opaque identity or revision, as in the crate example.
///
/// # Errors
///
/// Reject a reserved token at the domain boundary.
pub fn fresh<T: Token>() -> Result<T, ZeroToken> { T::from_bytes(*Uuid::new_v4().as_bytes()) }

/// Transaction identity for retry and recovery. It conveys no authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Receipt(pub(crate) Uuid);

impl Receipt {
    /// Export for a pending request journal, e.g. before a process restart.
    #[must_use]
    pub const fn bytes(self) -> [u8; 16] { self.0.into_bytes() }
    /// Reconstitute a stored lookup key, e.g. from [`Self::bytes`].
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self { Self(Uuid::from_bytes(bytes)) }
}

/// Information attached to each live publication.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Metadata {
    /// Positive provider schema version.
    pub schema: NonZeroU32,
    /// SHA-256 of the provider's canonical selector declarations.
    pub selectors: [u8; 32],
    /// Semantic references independent of presentation.
    pub links: Arc<[ObjectId]>,
}

impl Metadata {
    /// Bind a provider contract and its links, as in the crate example.
    ///
    /// # Errors
    ///
    /// Reject an unversioned provider or more than 1024 outgoing links.
    pub fn new(version: u32, contract: &[u8], links: Vec<ObjectId>) -> Result<Self, StoreError> {
        if links.len() > 1024 {
            return Err(StoreError::Capacity);
        }
        Ok(Self {
            schema: NonZeroU32::new(version).ok_or(StoreError::Metadata)?,
            selectors: wire::checksum(contract),
            links: links.into(),
        })
    }
}

/// A history transition with provider metadata for newly supplied bytes.
#[derive(Clone)]
pub struct Edit {
    /// Checked by the shared Enfilade state machine.
    pub(crate) change: Change,
    /// Restore inherits the source metadata. Delete carries none.
    pub(crate) meta: Option<Metadata>,
}

impl Edit {
    /// Publish an object for the first time, as in the crate example.
    #[must_use]
    pub const fn create(
        object: ObjectId,
        revision: Revision,
        payload: Payload,
        metadata: Metadata,
    ) -> Self {
        Self {
            change: Change {
                object,
                revision,
                mutation: Mutation::Create(payload),
            },
            meta: Some(metadata),
        }
    }

    /// Update an existing object, e.g. a schema migration with an expected head.
    #[must_use]
    pub fn replace(
        object: ObjectId,
        expected: Revision,
        revision: Revision,
        content: (Metadata, Arc<[u8]>),
    ) -> Self {
        let (meta, bytes) = content;
        Self {
            change: Change {
                object,
                revision,
                mutation: Mutation::Replace { expected, bytes },
            },
            meta: Some(meta),
        }
    }

    /// Restore a previous revision under a fresh token, e.g. for undo.
    #[must_use]
    pub const fn restore(
        object: ObjectId,
        expected: Revision,
        revision: Revision,
        source: Revision,
    ) -> Self {
        Self {
            change: Change {
                object,
                revision,
                mutation: Mutation::Restore { expected, source },
            },
            meta: None,
        }
    }

    /// Retire an object, preserving history for [`Self::restore`].
    #[must_use]
    pub const fn delete(object: ObjectId, expected: Revision, revision: Revision) -> Self {
        Self {
            change: Change {
                object,
                revision,
                mutation: Mutation::Delete { expected },
            },
            meta: None,
        }
    }

    /// Resolve inherited metadata and reject silent schema downgrades.
    pub(crate) fn metadata(
        &self,
        prior: &HashMap<Revision, Metadata>,
    ) -> Result<Option<Metadata>, StoreError> {
        match &self.change.mutation {
            Mutation::Restore { source, .. } => prior
                .get(source)
                .cloned()
                .map(Some)
                .ok_or_else(|| HistoryError::InvalidSource.into()),
            Mutation::Replace { expected, .. } => {
                let next = self.meta.as_ref().ok_or(StoreError::Metadata)?;
                if prior
                    .get(expected)
                    .is_some_and(|old| old.schema > next.schema)
                {
                    return Err(StoreError::Metadata);
                }
                Ok(Some(next.clone()))
            }
            _ => Ok(self.meta.clone()),
        }
    }

    /// Measure provider bytes before base64 encoding.
    fn length(&self) -> usize {
        match &self.change.mutation {
            Mutation::Create(Payload { bytes, .. }) | Mutation::Replace { bytes, .. } => {
                bytes.len()
            }
            Mutation::Delete { .. } | Mutation::Restore { .. } => 0,
        }
    }
}

/// One atomic edit set and the other heads it depends on.
#[derive(Clone)]
pub struct Batch {
    /// Runtime-allocated request identity.
    pub(crate) receipt: Receipt,
    /// Affected objects.
    pub(crate) edits: Vec<Edit>,
    /// Extended read set for cross-object consistency.
    pub(crate) reads: Vec<(ObjectId, Revision)>,
}

impl Batch {
    /// Start a request, e.g. one note and two embedded objects.
    #[must_use]
    pub fn new(edits: Vec<Edit>) -> Self {
        Self {
            receipt: Receipt(Uuid::new_v4()),
            edits,
            reads: vec![],
        }
    }
    /// Require a source revision to remain current, e.g. a live formula input.
    #[must_use]
    pub fn requiring(mut self, object: ObjectId, revision: Revision) -> Self {
        self.reads.push((object, revision));
        self
    }
    /// Retain this key before sending a request for publication.
    #[must_use]
    pub const fn receipt(&self) -> Receipt { self.receipt }

    /// Limit work before constructing a second copy of the supplied data.
    pub(crate) fn validate(&self) -> Result<(), StoreError> {
        if !(1..=64).contains(&self.edits.len()) || self.reads.len() > 1024 {
            return Err(StoreError::Capacity);
        }
        let mut budget = ByteBudget::new(ByteCount::new(8 * 1024 * 1024));
        for edit in &self.edits {
            if edit.meta.as_ref().is_some_and(|m| m.links.len() > 1024) {
                return Err(StoreError::Capacity);
            }
            budget
                .try_reserve(ByteCount::new(edit.length() as u64))
                .map_err(|_| StoreError::Capacity)?;
        }
        Ok(())
    }
}
