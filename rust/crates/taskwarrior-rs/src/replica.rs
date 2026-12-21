//! The TaskChampion replica type used by [`TaskDb`].
//!
//! TaskChampion 3's [`taskchampion::Replica`] is generic over its storage.
//! [`Storage`] erases that, so one [`Replica`] type covers the on-disk SQLite
//! database, in-memory storage (tests), or any other
//! [`taskchampion::storage::Storage`].
//!
//! [`TaskDb`]: crate::TaskDb

use async_trait::async_trait;
use std::path::Path;
use taskchampion::storage::inmemory::InMemoryStorage;
use taskchampion::storage::{AccessMode, StorageTxn};
use taskchampion::{Error, SqliteStorage};

/// A TaskChampion replica over type-erased [`Storage`].
pub type Replica = taskchampion::Replica<Storage>;

/// Type-erased TaskChampion storage.
pub struct Storage(Box<dyn taskchampion::storage::Storage>);

impl Storage {
    /// Wrap any TaskChampion storage implementation.
    pub fn new(storage: impl taskchampion::storage::Storage + 'static) -> Self {
        Self(Box::new(storage))
    }

    /// Storage that lives only in memory.
    pub fn in_memory() -> Self {
        Self::new(InMemoryStorage::new())
    }

    /// The SQLite database in `taskdb_dir` (`taskchampion.sqlite3`).
    pub async fn sqlite(
        taskdb_dir: impl AsRef<Path>,
        access_mode: AccessMode,
        create_if_missing: bool,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            SqliteStorage::new(taskdb_dir, access_mode, create_if_missing).await?,
        ))
    }
}

#[async_trait]
impl taskchampion::storage::Storage for Storage {
    async fn txn<'a>(&'a mut self) -> Result<Box<dyn StorageTxn + Send + 'a>, Error> {
        self.0.txn().await
    }
}
