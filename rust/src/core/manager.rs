//! Async handle around [`TaskDb`] for the Flutter API.
//!
//! `TaskDb` is async, so the Flutter-facing methods await it directly. A
//! Tokio mutex serialises access (commands run one at a time, in arrival
//! order), as the former worker thread did. The Taskwarrior domain logic
//! itself lives in the `taskwarrior-rs` crate.

use super::tls;
use super::{
    ConfigIssue, CreateTaskParams, Pagination, Query, QueryResult, QueueLimits, QueuePages, Result,
    TaskDb, TaskError, TaskFilter, TaskLabels, TaskQueue, TaskSnapshot, Taskrc, UpdateTaskParams,
};
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex as StdMutex, PoisonError, Weak};
use std::time::Instant;
use tokio::sync::{Mutex, MutexGuard, OwnedMutexGuard};
use tracing::{debug, info};

/// Logs how long a command took when dropped.
struct CommandTimer {
    kind: &'static str,
    slow: bool,
    started_at: Instant,
}

impl CommandTimer {
    fn start(kind: &'static str) -> Self {
        let slow = matches!(kind, "sync" | "import_tasks" | "export_tasks");
        debug!(command = kind, slow, "started command");
        Self {
            kind,
            slow,
            started_at: Instant::now(),
        }
    }
}

impl Drop for CommandTimer {
    fn drop(&mut self) {
        let elapsed_ms = self.started_at.elapsed().as_millis();
        if self.slow {
            info!(command = self.kind, elapsed_ms, "completed slow command");
        } else {
            debug!(command = self.kind, elapsed_ms, "completed command");
        }
    }
}

/// One lock per profile directory, shared by every manager that has it open.
///
/// Even listing tasks can write (it adds due recurring instances), so two
/// managers on one database, such as the app's and a home-screen widget's,
/// must not interleave.
type DirLock = Arc<Mutex<()>>;
static DIR_LOCKS: LazyLock<StdMutex<HashMap<PathBuf, Weak<Mutex<()>>>>> =
    LazyLock::new(Default::default);

fn dir_lock(directory: &str) -> DirLock {
    // `components` drops trailing and repeated slashes.
    let key: PathBuf = Path::new(directory).components().collect();
    let mut locks = DIR_LOCKS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(lock) = locks.get(&key).and_then(Weak::upgrade) {
        return lock;
    }
    locks.retain(|_, lock| lock.strong_count() > 0);
    let lock = DirLock::default();
    locks.insert(key, Arc::downgrade(&lock));
    lock
}

struct Engine {
    db: TaskDb,
    dir_lock: Option<DirLock>,
}

/// The database, held together with its directory's lock.
struct DbGuard<'a> {
    engine: MutexGuard<'a, Engine>,
    _dir: Option<OwnedMutexGuard<()>>,
}

impl Deref for DbGuard<'_> {
    type Target = TaskDb;
    fn deref(&self) -> &TaskDb {
        &self.engine.db
    }
}

impl DerefMut for DbGuard<'_> {
    fn deref_mut(&mut self) -> &mut TaskDb {
        &mut self.engine.db
    }
}

async fn lock_db(engine: &Mutex<Engine>) -> DbGuard<'_> {
    let engine = engine.lock().await;
    let _dir = match &engine.dir_lock {
        Some(lock) => Some(Arc::clone(lock).lock_owned().await),
        None => None,
    };
    DbGuard { engine, _dir }
}

/// async task engine; access to the TaskChampion replica is serialised
pub struct TaskManager {
    engine: Arc<Mutex<Engine>>,
}

impl Default for TaskManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskManager {
    /// creates a new engine handle
    pub fn new() -> Self {
        tls::ensure_init();
        Self {
            engine: Arc::new(Mutex::new(Engine {
                db: TaskDb::new(),
                dir_lock: None,
            })),
        }
    }

    async fn lock(&self) -> DbGuard<'_> {
        lock_db(&self.engine).await
    }

    /// loads or creates the profile-backed TaskChampion db
    pub async fn load_profile(&self, directory_path: String) -> Result<()> {
        let _t = CommandTimer::start("load_profile");
        let mut engine = self.engine.lock().await;
        let lock = dir_lock(&directory_path);
        engine.dir_lock = Some(Arc::clone(&lock));
        let _dir = lock.lock().await;
        engine.db.load_profile(directory_path).await
    }

    /// executes the query contract
    pub async fn query_tasks(&self, query: Query) -> Result<QueryResult> {
        let _t = CommandTimer::start("query_tasks");
        self.lock().await.query_tasks(query).await
    }

    /// compatibility wrapper for the app's current list api
    pub async fn list_tasks(
        &self,
        filter: TaskFilter,
        queue: Option<TaskQueue>,
        pagination: Pagination,
    ) -> Result<QueryResult> {
        let query = Query::from_filter(filter, pagination.offset, pagination.limit);
        match queue {
            Some(queue) => {
                let _t = CommandTimer::start("query_queue");
                self.lock().await.query_queue(query, queue).await
            }
            None => self.query_tasks(query).await,
        }
    }

    pub async fn query_queues(
        &self,
        filter: TaskFilter,
        limits: QueueLimits,
    ) -> Result<QueuePages> {
        let _t = CommandTimer::start("query_queues");
        self.lock().await.query_queues(filter, limits).await
    }

    pub async fn get_task(&self, uuid_str: String) -> Result<TaskSnapshot> {
        let _t = CommandTimer::start("get_task");
        self.lock().await.get_task(uuid_str).await
    }

    pub async fn get_tasks(&self, uuid_strs: Vec<String>) -> Result<Vec<TaskSnapshot>> {
        let _t = CommandTimer::start("get_tasks");
        self.lock().await.get_tasks(uuid_strs).await
    }

    pub async fn task_labels(&self) -> Result<TaskLabels> {
        let _t = CommandTimer::start("task_labels");
        self.lock().await.task_labels().await
    }

    pub async fn count_undo_points(&self) -> Result<usize> {
        let _t = CommandTimer::start("count_undo_points");
        self.lock().await.count_undo_points().await
    }

    pub async fn undo(&self) -> Result<Option<Vec<String>>> {
        let _t = CommandTimer::start("undo");
        self.lock().await.undo().await
    }

    pub async fn add_task(&self, params: CreateTaskParams) -> Result<String> {
        let _t = CommandTimer::start("add_task");
        self.lock().await.add_task(params).await
    }

    pub async fn set_recurrence_limit(&self, limit: usize) -> Result<()> {
        let _t = CommandTimer::start("set_recurrence_limit");
        self.lock().await.set_recurrence_limit(limit).await
    }

    pub async fn validate_taskrc(&self, content: String) -> Result<Vec<ConfigIssue>> {
        Ok(Taskrc::validate(&content))
    }

    pub async fn update_task(&self, uuid_str: String, params: UpdateTaskParams) -> Result<()> {
        let _t = CommandTimer::start("update_task");
        self.lock().await.update_task(uuid_str, params).await
    }

    pub async fn complete_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        let _t = CommandTimer::start("complete_tasks");
        self.lock().await.complete_tasks(uuid_strs).await
    }

    pub async fn done_task_single(&self, uuid_str: String) -> Result<()> {
        let _t = CommandTimer::start("done_task_single");
        self.lock().await.done_task_single(uuid_str).await
    }

    pub async fn done_task_series(&self, uuid_str: String) -> Result<()> {
        let _t = CommandTimer::start("done_task_series");
        self.lock().await.done_task_series(uuid_str)
    }

    pub async fn delete_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        let _t = CommandTimer::start("delete_tasks");
        self.lock().await.delete_tasks(uuid_strs).await
    }

    pub async fn delete_task_single(&self, uuid_str: String) -> Result<()> {
        let _t = CommandTimer::start("delete_task_single");
        self.lock().await.delete_task_single(uuid_str).await
    }

    pub async fn delete_task_series(&self, uuid_str: String) -> Result<()> {
        let _t = CommandTimer::start("delete_task_series");
        self.lock().await.delete_task_series(uuid_str).await
    }

    pub async fn start_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        let _t = CommandTimer::start("start_tasks");
        self.lock().await.start_tasks(uuid_strs).await
    }

    pub async fn stop_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        let _t = CommandTimer::start("stop_tasks");
        self.lock().await.stop_tasks(uuid_strs).await
    }

    /// compatibility wrapper retaining the app's current naming
    pub async fn done_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        self.complete_tasks(uuid_strs).await
    }

    /// Syncs with the server.
    ///
    /// `TaskDb::sync`'s future is not `Send` (TaskChampion's `Server` trait
    /// is not), so it runs on a blocking-pool thread via `Handle::block_on`,
    /// still on this runtime's reactor, which the HTTP client needs.
    pub async fn sync(
        &self,
        url: String,
        client_id: String,
        encryption_secret: String,
    ) -> Result<()> {
        let _t = CommandTimer::start("sync");
        let engine = Arc::clone(&self.engine);
        let handle = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            handle.block_on(async move {
                lock_db(&engine)
                    .await
                    .sync(url, client_id, encryption_secret)
                    .await
            })
        })
        .await
        .map_err(|e| TaskError::internal(format!("Sync task failed: {e}")))?
    }

    pub async fn export_tasks(&self, include_deleted: bool) -> Result<String> {
        let _t = CommandTimer::start("export_tasks");
        self.lock().await.export_tasks(include_deleted).await
    }

    pub async fn import_tasks(&self, json_data: String) -> Result<usize> {
        let _t = CommandTimer::start("import_tasks");
        self.lock().await.import_tasks(json_data).await
    }

    pub async fn get_all_config(&self) -> Result<Vec<(String, String)>> {
        Ok(self.lock().await.get_all_config())
    }

    pub async fn get_config_value(&self, key: String) -> Result<Option<String>> {
        Ok(self.lock().await.get_config_value(key))
    }

    pub async fn set_config_value(&self, key: String, value: String) -> Result<()> {
        let _t = CommandTimer::start("set_config_value");
        self.lock().await.set_config_value(key, value)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{TaskSnapshot, TaskStatus};
    use super::*;
    use std::collections::HashSet;

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    async fn list(manager: &TaskManager) -> Vec<TaskSnapshot> {
        let filter = TaskFilter {
            status: None,
            project: None,
            tags: vec![],
            search_term: None,
        };
        let query = Query::from_filter(filter, 0, 1000);
        manager.query_tasks(query).await.unwrap().tasks
    }

    #[test]
    fn managers_of_one_directory_do_not_duplicate_recurring_instances() {
        let dir = std::env::temp_dir().join(format!("taskdroid-manager-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.to_str().unwrap().to_string();

        block_on(async {
            let manager = TaskManager::new();
            manager.load_profile(path.clone()).await.unwrap();
            let params = CreateTaskParams {
                description: "water plants".into(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                due: Some("2030-01-01T00:00:00Z".into()),
                wait: None,
                scheduled: None,
                recurrence: Some("daily".into()),
                until: None,
                udas: vec![],
            };
            manager.add_task(params).await.unwrap();
        });
        // Leaves instances for the next managers to create.
        std::fs::write(dir.join("taskrc"), "recurrence.limit=20\n").unwrap();

        // All list at once, right after opening.
        let barrier = Arc::new(std::sync::Barrier::new(3));
        let threads: Vec<_> = ["", "/", "//"]
            .map(|suffix| format!("{path}{suffix}"))
            .into_iter()
            .map(|path| {
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    block_on(async {
                        let manager = TaskManager::new();
                        manager.load_profile(path).await.unwrap();
                        barrier.wait();
                        list(&manager).await;
                    })
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }

        let dues: Vec<_> = block_on(async {
            let manager = TaskManager::new();
            manager.load_profile(path.clone()).await.unwrap();
            let tasks = list(&manager).await;
            tasks
                .into_iter()
                .filter(|task| task.core.status == TaskStatus::Pending)
                .map(|task| task.core.due)
                .collect()
        });
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(dues.len(), 20);
        assert_eq!(dues.iter().collect::<HashSet<_>>().len(), 20);
    }
}
