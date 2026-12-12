//! Semantic identities and checked publication of immutable revisions.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    sync::Arc,
};

mod identity;
pub use identity::{
    ObjectId,
    ProviderId,
    ProviderIdError,
    Revision,
    Token,
    TokenBytes,
    ZeroToken,
    is_registration_key,
};

/// Uninterpreted content, including fields introduced by newer providers.
#[derive(Clone, Eq, PartialEq)]
pub struct Payload {
    /// Provider responsible for interpreting the bytes.
    pub provider: ProviderId,
    /// Immutable provider data. History and restored heads share the allocation.
    pub bytes: Arc<[u8]>,
}

impl fmt::Debug for Payload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Payload")
            .field("provider", &self.provider)
            .field("length", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

/// One transition from the committed head.
#[derive(Clone, Eq, PartialEq)]
pub enum Mutation {
    /// Start a history only if the object has never existed.
    Create(Payload),
    /// Replace live content under the same provider.
    Replace {
        /// Required current revision.
        expected: Revision,
        /// New provider data.
        bytes: Arc<[u8]>,
    },
    /// Retire an identity while preserving its ancestors.
    Delete {
        /// Required live revision.
        expected: Revision,
    },
    /// Restore an earlier value under a fresh revision, including undo.
    Restore {
        /// Required current revision, possibly a tombstone.
        expected: Revision,
        /// Live revision of this same object to restore.
        source: Revision,
    },
}

/// An operation with its runtime-allocated identity and publication token.
#[derive(Clone, Eq, PartialEq)]
pub struct Change {
    /// Subject of the change.
    pub object: ObjectId,
    /// Fresh publication token.
    pub revision: Revision,
    /// Transition requested by the coordinator.
    pub mutation: Mutation,
}

/// An immutable step in a single object's linear history.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    /// Identity to which this revision belongs.
    pub object: ObjectId,
    /// Immediate predecessor, absent only at creation.
    pub parent: Option<Revision>,
    /// A tombstone retains its identity but has no live content.
    pub payload: Option<Payload>,
}

/// Publication failures preserve the complete prior state.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum HistoryError {
    /// An object appears twice in the proposed batch.
    #[error("multiple changes to the same object")]
    DuplicateChange,
    /// A previously allocated revision would be reused.
    #[error("revision already exists")]
    RevisionCollision,
    /// A creation targets an existing or retired object.
    #[error("object identity already exists")]
    IdentityCollision,
    /// Compare-and-swap failed, including missing targets.
    #[error("expected revision is not current")]
    Conflict,
    /// An edit or deletion targets a tombstone.
    #[error("object is retired")]
    Retired,
    /// A requested source is unknown, foreign or deleted.
    #[error("restore requires live content in this object's history")]
    InvalidSource,
}

/// In-memory history owned exclusively by the runtime coordinator.
///
/// # Examples
///
/// ```
/// use cabochon_enfilade::{
///     Change,
///     History,
///     Mutation,
///     ObjectId,
///     Payload,
///     ProviderId,
///     Revision,
///     Token,
/// };
/// let object = ObjectId::from_bytes([1; 16])?;
/// let revision = Revision::from_bytes([2; 16])?;
/// let payload = Payload {
///     provider: ProviderId::try_new("example.currency")?,
///     bytes: vec![42].into(),
/// };
/// let mut history = History::default();
/// history.publish(vec![Change {
///     object,
///     revision,
///     mutation: Mutation::Create(payload),
/// }])?;
/// assert_eq!(history.head(object), Some(revision), "publication missing");
/// # Ok::<(),Box<dyn std::error::Error>>(())
/// ```
#[derive(Default)]
pub struct History {
    /// Includes the latest tombstone of each retired identity.
    heads: HashMap<ObjectId, Revision>,
    /// Retain every allocated revision, including prior tombstones.
    records: HashMap<Revision, Record>,
}

impl History {
    /// Look up the current revision, including a tombstone. See [`History`].
    #[must_use]
    pub fn head(&self, object: ObjectId) -> Option<Revision> { self.heads.get(&object).copied() }

    /// Inspect an exact revision, e.g. a pinned reference or predecessor.
    #[must_use]
    pub fn record(&self, revision: Revision) -> Option<&Record> { self.records.get(&revision) }

    /// Validate a complete batch against one snapshot before changing any head.
    /// The empty batch leaves the history unchanged. See [`History`].
    ///
    /// # Errors
    ///
    /// Returns the first conflicting identity, revision or transition.
    pub fn publish(&mut self, batch: Vec<Change>) -> Result<(), HistoryError> {
        let mut objects = HashSet::new();
        let mut pending = HashMap::new();
        for change in batch {
            if !objects.insert(change.object) {
                return Err(HistoryError::DuplicateChange);
            }
            let revision = change.revision;
            if self.records.contains_key(&revision) || pending.contains_key(&revision) {
                return Err(HistoryError::RevisionCollision);
            }
            pending.insert(revision, self.stage(change)?);
        }
        for (revision, record) in pending {
            self.heads.insert(record.object, revision);
            self.records.insert(revision, record);
        }
        Ok(())
    }

    /// Check the expected head before consulting any historical source.
    fn stage(&self, change: Change) -> Result<Record, HistoryError> {
        let object = change.object;
        let parent = self.head(object);
        let payload = match change.mutation {
            Mutation::Create(payload) => {
                if parent.is_some() {
                    return Err(HistoryError::IdentityCollision);
                }
                Some(payload)
            }
            Mutation::Replace { expected, bytes } => {
                let prior = self
                    .current(parent, expected)?
                    .payload
                    .as_ref()
                    .ok_or(HistoryError::Retired)?;
                Some(Payload {
                    provider: prior.provider.clone(),
                    bytes,
                })
            }
            Mutation::Delete { expected } => {
                self.current(parent, expected)?
                    .payload
                    .as_ref()
                    .ok_or(HistoryError::Retired)?;
                None
            }
            Mutation::Restore { expected, source } => {
                self.current(parent, expected)?;
                // Every accepted transition extends the current head. A record
                // for this identity therefore cannot be on a divergent branch.
                let prior = self
                    .record(source)
                    .filter(|r| r.object == object)
                    .and_then(|r| r.payload.as_ref())
                    .ok_or(HistoryError::InvalidSource)?;
                Some(prior.clone())
            }
        };
        Ok(Record {
            object,
            parent,
            payload,
        })
    }

    /// Require the expected revision to belong to this object and be current.
    fn current(
        &self,
        parent: Option<Revision>,
        expected: Revision,
    ) -> Result<&Record, HistoryError> {
        parent
            .filter(|&head| head == expected)
            .and_then(|head| self.record(head))
            .ok_or(HistoryError::Conflict)
    }
}
