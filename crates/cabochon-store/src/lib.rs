//! Bounded, portable histories of opaque provider objects.
//!
//! # Examples
//!
//! ```
//! use cabochon_enfilade::{ObjectId, Payload, ProviderId};
//! use cabochon_store::{Batch, Edit, Metadata, Project, fresh};
//! let object: ObjectId = fresh()?;
//! let revision = fresh()?;
//! let metadata = Metadata::new(1, b"read", vec![])?;
//! let provider = ProviderId::try_new("sample.note")?;
//! let edit = Edit::create(
//!     object,
//!     revision,
//!     Payload {
//!         provider,
//!         bytes: b"hello".to_vec().into(),
//!     },
//!     metadata,
//! );
//! let mut project = Project::default();
//! project.publish(&Batch::new(vec![edit]))?;
//! let reopened = Project::import(project.export())?;
//! assert_eq!(reopened.head(object), Some(revision), "lost head");
//! # Ok::<(),Box<dyn std::error::Error>>(())
//! ```

mod database;
pub use database::{Decision, LocalStore, StorageFailure};

mod model;
mod wire;
use std::collections::{HashMap, HashSet};

use cabochon_enfilade::{History, HistoryError, ObjectId, Record, Revision};
pub use model::{Batch, Edit, Metadata, Receipt, fresh};

/// Maximum number of portable bytes in a project, including payloads.
pub const LIMIT: usize = 16 * 1024 * 1024;
/// Keep both live and historical indexes bounded.
const REVISIONS: usize = 16_384;
/// Discriminate empty projects from missing or truncated files.
const MAGIC: &[u8] = b"cabochon-project-1\n";

/// A failed publication leaves the previous project available.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// A project import would discard a committed revision.
    #[error("transfer does not extend the current project")]
    Diverged,
    /// Authority was absent at the final import check.
    #[error("project import denied")]
    Denied,
    /// Project directory access failed.
    #[error("project file unavailable")]
    File(#[from] std::io::Error),
    /// A storage operation failed.
    #[error(transparent)]
    Storage(#[from] StorageFailure),
    /// A previous transaction was interrupted.
    #[error("reopen the project and check the transaction receipt")]
    Reopen,
    /// The project or proposed update exceeds an adapter budget.
    #[error("project capacity exceeded")]
    Capacity,
    /// The archive is missing its header or contains a partial record.
    #[error("incomplete or unsupported project format")]
    Format,
    /// Invalid envelope without exposing provider bytes.
    #[error("invalid project record {record} at {field}")]
    Invalid {
        /// One-based batch index.
        record: usize,
        /// Field name or bounded diagnostic category.
        field: String,
    },
    /// A writer supplied an incomplete or inconsistent edit.
    #[error("invalid provider metadata")]
    Metadata,
    /// Existing transaction with a different request.
    #[error("transaction identity collision")]
    Collision,
    /// Invalid revision or identity transition.
    #[error(transparent)]
    History(#[from] HistoryError),
}

/// Validated project plus the exact serialized transactions retained for export.
pub struct Project {
    /// Sole authority on ancestry, provider continuity and tombstones.
    history: History,
    /// Immutable metadata indexed by live revision.
    metadata: HashMap<Revision, Metadata>,
    /// Successful decisions and request checksums.
    decisions: HashMap<Receipt, [u8; 32]>,
    /// Original serialized data, including unrecognized fields.
    bytes: Vec<u8>,
    /// Includes tombstones in the capacity bound.
    count: usize,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            history: History::default(),
            metadata: HashMap::new(),
            decisions: HashMap::new(),
            bytes: MAGIC.to_vec(),
            count: 0,
        }
    }
}

impl Project {
    /// Import a complete project, e.g. the bytes returned by [`Self::export`].
    ///
    /// # Errors
    ///
    /// Reject a partial batch, malformed identity, conflict or exceeded limit.
    pub fn import(bytes: &[u8]) -> Result<Self, StoreError> {
        if bytes.len() > LIMIT {
            return Err(StoreError::Capacity);
        }
        let mut remaining = bytes.strip_prefix(MAGIC).ok_or(StoreError::Format)?;
        let mut project = Self::default();
        while !remaining.is_empty() {
            let end = memchr::memchr(b'\n', remaining).ok_or(StoreError::Format)?;
            let (line, rest) = remaining.split_at(end + 1);
            let batch = wire::decode(line, project.decisions.len() + 1)?;
            project.apply(&batch, line)?;
            remaining = rest;
        }
        Ok(project)
    }

    /// Export the committed closure including earlier revisions, as in [Project].
    #[must_use]
    pub fn export(&self) -> &[u8] { &self.bytes }

    /// Return the current token, including a tombstone. See the crate example.
    #[must_use]
    pub fn head(&self, object: ObjectId) -> Option<Revision> { self.history.head(object) }

    /// Read an immutable historical record, e.g. a pinned note.
    #[must_use]
    pub fn record(&self, revision: Revision) -> Option<&Record> { self.history.record(revision) }

    /// Resolve a live revision's envelope, e.g. for link traversal.
    #[must_use]
    pub fn metadata(&self, revision: Revision) -> Option<&Metadata> { self.metadata.get(&revision) }

    /// Traverse current links iteratively. A missing target remains in the
    /// result, so a disconnected provider cannot remove a reference.
    #[must_use]
    pub fn reachable(&self, start: ObjectId) -> HashSet<ObjectId> {
        let mut seen = HashSet::new();
        let mut work = vec![start];
        while let Some(id) = work.pop() {
            if seen.insert(id)
                && let Some(meta) = self.head(id).and_then(|r| self.metadata(r))
            {
                work.extend(meta.links.iter().copied());
            }
        }
        seen
    }

    /// Apply a complete batch. Retrying the identical batch is idempotent.
    ///
    /// # Errors
    ///
    /// Reject stale or conflicting requests before changing the project.
    pub fn publish(&mut self, batch: &Batch) -> Result<(), StoreError> {
        let line = wire::encode(batch)?;
        if self.committed(batch.receipt, &line)? {
            return Ok(());
        }
        self.apply(batch, &line)
    }

    /// Verify that a lost reply concerned the same request.
    fn committed(&self, receipt: Receipt, line: &[u8]) -> Result<bool, StoreError> {
        match self.decisions.get(&receipt) {
            None => Ok(false),
            Some(digest) if *digest == wire::checksum(line) => Ok(true),
            Some(_) => Err(StoreError::Collision),
        }
    }

    /// Prepare all metadata before the single in-memory commit.
    fn apply(&mut self, batch: &Batch, line: &[u8]) -> Result<(), StoreError> {
        if self.decisions.contains_key(&batch.receipt) {
            return Err(StoreError::Collision);
        }
        if self.bytes.len().saturating_add(line.len()) > LIMIT
            || self.count.saturating_add(batch.edits.len()) > REVISIONS
        {
            return Err(StoreError::Capacity);
        }
        batch.validate()?;
        for (object, expected) in &batch.reads {
            if self.head(*object) != Some(*expected) {
                return Err(HistoryError::Conflict.into());
            }
        }
        let mut staged = Vec::new();
        for edit in &batch.edits {
            if let Some(meta) = edit.metadata(&self.metadata)? {
                staged.push((edit.change.revision, meta));
            }
        }
        self.history
            .publish(batch.edits.iter().map(|edit| edit.change.clone()).collect())?;
        self.metadata.extend(staged);
        self.decisions.insert(batch.receipt, wire::checksum(line));
        self.count += batch.edits.len();
        self.bytes.extend_from_slice(line);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
