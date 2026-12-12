//! Exclusive project coordinator with durable preparation and decision records.
use std::sync::Arc;

use cap_std::{
    ambient_authority,
    fs_utf8::{Dir, OpenOptions},
};
use redb::{
    Database,
    ReadableDatabase,
    ReadableTable,
    ReadableTableMetadata,
    TableDefinition,
    backends::FileBackend,
};

use crate::{Batch, Project, Receipt, StoreError, wire};

/// Complete visible project plus a private outstanding request.
const DATA: TableDefinition<&str, &[u8]> = TableDefinition::new("project-v1");
/// Aborted requests retain only their identity and request checksum.
const ABORTS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("aborted-v1");
/// No process can acknowledge a preparation outside this store's exclusive lock.
const PENDING: &str = "pending";
/// Committed portable log.
const VISIBLE: &str = "visible";

/// Outcomes remain queryable after losing a reply.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// All new heads belong to one pinned snapshot.
    Committed,
    /// No head was published.
    Aborted,
}

/// A single local writer, shared with readers via immutable snapshots.
/// Open an existing project using `LocalStore::open("project")?`.
pub struct LocalStore {
    /// The database lock fences concurrent coordinators.
    db: Database,
    /// Last acknowledged snapshot.
    visible: Arc<Project>,
    /// An interrupted write requires reopening before another operation.
    uncertain: bool,
}

/// Keep database implementation types out of the application interface.
#[derive(Debug, thiserror::Error)]
#[error("local project database operation failed")]
pub struct StorageFailure(#[source] Box<redb::Error>);

/// Retain the underlying cause for local diagnosis.
fn storage(error: impl Into<redb::Error>) -> StoreError {
    StorageFailure(Box::new(error.into())).into()
}

impl LocalStore {
    /// Open or initialize a local project in an existing directory.
    /// For example, use `LocalStore::open(".")?` in a project directory.
    ///
    /// # Errors
    ///
    /// Fail closed on conflicting access, corrupt data or recovery failure.
    pub fn open(path: &str) -> Result<Self, StoreError> {
        let dir = Dir::open_ambient_dir(path, ambient_authority())?;
        let file = dir.open_with(
            "project.redb",
            OpenOptions::new().read(true).write(true).create(true),
        )?;
        let db = Database::builder()
            .set_cache_size(8 * 1024 * 1024)
            .create_with_backend(FileBackend::new(file.into_std()))
            .map_err(storage)?;
        let project = recover(&db)?;
        Ok(Self {
            db,
            visible: Arc::new(project),
            uncertain: false,
        })
    }

    /// Pin the complete set of committed heads, e.g. before drawing a note.
    ///
    /// # Errors
    ///
    /// Require recovery if an earlier write returned an ambiguous result.
    pub fn snapshot(&self) -> Result<Arc<Project>, StoreError> {
        self.ready()?;
        Ok(self.visible.clone())
    }

    /// Install a project transfer, e.g. after choosing a destination.
    /// An existing history must be an exact prefix of the supplied history.
    /// The runtime owns the final import authorization check.
    ///
    /// # Errors
    ///
    /// Refuse divergence, a previously aborted receipt, denied authority,
    /// malformed content or a failed database operation.
    pub fn install(
        &mut self,
        bytes: &[u8],
        authorize: impl FnOnce() -> bool,
    ) -> Result<(), StoreError> {
        self.ready()?;
        let candidate = Project::import(bytes)?;
        if !bytes.starts_with(self.visible.export()) {
            return Err(StoreError::Diverged);
        }
        let read = self.db.begin_read().map_err(storage)?;
        let aborted = read.open_table(ABORTS).map_err(storage)?;
        for key in candidate.decisions.keys() {
            if aborted
                .get(key.bytes().as_slice())
                .map_err(storage)?
                .is_some()
            {
                return Err(StoreError::Collision);
            }
        }
        if !authorize() {
            return Err(StoreError::Denied);
        }
        let write = self.db.begin_write().map_err(storage)?;
        write
            .open_table(DATA)
            .map_err(storage)?
            .insert(VISIBLE, bytes)
            .map_err(storage)?;
        self.uncertain = true;
        write.commit().map_err(storage)?;
        self.visible = Arc::new(candidate);
        self.uncertain = false;
        Ok(())
    }

    /// Resolve a lost response by its original [`Receipt`].
    ///
    /// # Errors
    ///
    /// Preserve any database read failure.
    pub fn decision(&self, key: Receipt) -> Result<Option<Decision>, StoreError> {
        self.ready()?;
        if self.visible.decisions.contains_key(&key) {
            return Ok(Some(Decision::Committed));
        }
        Ok(self.aborted(key)?.map(|_| Decision::Aborted))
    }

    /// Read the digest for an aborted transaction without reviving its grant.
    fn aborted(&self, key: Receipt) -> Result<Option<Vec<u8>>, StoreError> {
        let read = self.db.begin_read().map_err(storage)?;
        let table = read.open_table(ABORTS).map_err(storage)?;
        Ok(table
            .get(key.bytes().as_slice())
            .map_err(storage)?
            .map(|value| value.value().to_vec()))
    }

    /// Fail closed until recovery reconciles the durable choice.
    const fn ready(&self) -> Result<(), StoreError> {
        if self.uncertain {
            Err(StoreError::Reopen)
        } else {
            Ok(())
        }
    }

    /// Publish a validated request. The trusted coordinator must recheck
    /// grants synchronously after preparation, e.g. `store.commit(&batch,
    /// || broker.is_authorized())`. Never perform provider I/O in this check.
    /// Identical retries return the recorded result without new work.
    ///
    /// # Errors
    ///
    /// Reject stale inputs, mismatched retries and failed writes. On an
    /// uncertain outcome reopen the store and query [`Self::decision`].
    pub fn commit(
        &mut self,
        batch: &Batch,
        authorize: impl FnOnce() -> bool,
    ) -> Result<Decision, StoreError> {
        self.ready()?;
        let line = wire::encode(batch)?;
        if let Some(result) = self.retry(batch.receipt, &line)? {
            return Ok(result);
        }
        let mut candidate = Project::import(self.visible.export())?;
        candidate.apply(batch, &line)?;
        self.prepare(&line)?;
        let outcome = self.decide(authorize, (batch.receipt, &line), candidate)?;
        self.uncertain = false;
        Ok(outcome)
    }

    /// A reused receipt cannot select a different request.
    fn retry(&self, key: Receipt, line: &[u8]) -> Result<Option<Decision>, StoreError> {
        if self.visible.committed(key, line)? {
            return Ok(Some(Decision::Committed));
        }
        match self.aborted(key)? {
            None => Ok(None),
            Some(hash) if hash == wire::checksum(line) => Ok(Some(Decision::Aborted)),
            Some(_) => Err(StoreError::Collision),
        }
    }

    /// Persist all participants together before the final authority check.
    fn prepare(&mut self, line: &[u8]) -> Result<(), StoreError> {
        let write = self.db.begin_write().map_err(storage)?;
        // Reserve space for a possible abort before accepting the request.
        if write
            .open_table(ABORTS)
            .map_err(storage)?
            .len()
            .map_err(storage)?
            >= 16_384
        {
            return Err(StoreError::Capacity);
        }
        write
            .open_table(DATA)
            .map_err(storage)?
            .insert(PENDING, line)
            .map_err(storage)?;
        self.uncertain = true;
        write.commit().map_err(storage)
    }

    /// Consume the preparation and publish every head in one durable commit.
    fn decide(
        &mut self,
        authorize: impl FnOnce() -> bool,
        request: (Receipt, &[u8]),
        candidate: Project,
    ) -> Result<Decision, StoreError> {
        let (key, line) = request;
        let write = self.db.begin_write().map_err(storage)?;
        let granted = authorize();
        {
            let mut data = write.open_table(DATA).map_err(storage)?;
            data.remove(PENDING)
                .map_err(storage)?
                .ok_or(StoreError::Reopen)?;
            if granted {
                data.insert(VISIBLE, candidate.export()).map_err(storage)?;
            } else {
                abort(&write, key, line)?;
            }
        }
        write.commit().map_err(storage)?;
        if granted {
            self.visible = Arc::new(candidate);
            Ok(Decision::Committed)
        } else {
            Ok(Decision::Aborted)
        }
    }
}

/// Record cancellation before dropping the candidate.
fn abort(write: &redb::WriteTransaction, key: Receipt, line: &[u8]) -> Result<(), StoreError> {
    write
        .open_table(ABORTS)
        .map_err(storage)?
        .insert(key.bytes().as_slice(), wire::checksum(line).as_slice())
        .map_err(storage)?;
    Ok(())
}

/// Recover before accepting any reads. An absent decision always aborts.
fn recover(db: &Database) -> Result<Project, StoreError> {
    let write = db.begin_write().map_err(storage)?;
    write.open_table(ABORTS).map_err(storage)?;
    let project = {
        let mut data = write.open_table(DATA).map_err(storage)?;
        let prior = data.get(VISIBLE).map_err(storage)?;
        let project = prior.as_ref().map_or_else(
            || Ok(Project::default()),
            |row| Project::import(row.value()),
        )?;
        drop(prior);
        if let Some(row) = data.remove(PENDING).map_err(storage)? {
            let line = row.value();
            let pending = wire::decode(line, project.decisions.len() + 1)?;
            abort(&write, pending.receipt, line)?;
        }
        project
    };
    write.commit().map_err(storage)?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    //! Direct database fixtures exercise failure states a safe writer prevents.
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::{ABORTS, DATA, LocalStore, StoreError, VISIBLE};

    #[rstest]
    fn full_receipt_table() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let mut store = LocalStore::open(directory.path().to_str().ok_or("tempdir")?)?;
        let write = store.db.begin_write()?;
        {
            let mut table = write.open_table(ABORTS)?;
            for key in 0u128..16_384 {
                table.insert(key.to_string().as_bytes(), [0; 32].as_slice())?;
            }
        }
        write.commit()?;
        assert_eq!(
            matches!(store.prepare(b"unused"), Err(StoreError::Capacity)),
            true,
            "prepared without space for abort"
        );
        assert_eq!(
            store.snapshot()?.export(),
            crate::Project::default().export(),
            "capacity refusal poisoned reads"
        );
        Ok(())
    }

    #[rstest]
    fn reject_corrupt_log() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().to_str().ok_or("tempdir")?;
        let store = LocalStore::open(path)?;
        let write = store.db.begin_write()?;
        write
            .open_table(DATA)?
            .insert(VISIBLE, b"corrupt".as_slice())?;
        write.commit()?;
        drop(store);
        assert_eq!(
            matches!(LocalStore::open(path), Err(StoreError::Format)),
            true,
            "replaced broken project"
        );
        Ok(())
    }
}
