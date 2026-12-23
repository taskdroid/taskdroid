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
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;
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

/// async task engine; access to the TaskChampion replica is serialised
pub struct TaskManager {
    db: Arc<Mutex<TaskDb>>,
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
            db: Arc::new(Mutex::new(TaskDb::new())),
        }
    }

    /// loads or creates the profile-backed TaskChampion db
    pub async fn load_profile(&self, directory_path: String) -> Result<()> {
        let _t = CommandTimer::start("load_profile");
        self.db.lock().await.load_profile(directory_path).await
    }

    /// executes the query contract
    pub async fn query_tasks(&self, query: Query) -> Result<QueryResult> {
        let _t = CommandTimer::start("query_tasks");
        self.db.lock().await.query_tasks(query).await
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
                self.db.lock().await.query_queue(query, queue).await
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
        self.db.lock().await.query_queues(filter, limits).await
    }

    pub async fn get_task(&self, uuid_str: String) -> Result<TaskSnapshot> {
        let _t = CommandTimer::start("get_task");
        self.db.lock().await.get_task(uuid_str).await
    }

    pub async fn get_tasks(&self, uuid_strs: Vec<String>) -> Result<Vec<TaskSnapshot>> {
        let _t = CommandTimer::start("get_tasks");
        self.db.lock().await.get_tasks(uuid_strs).await
    }

    pub async fn task_labels(&self) -> Result<TaskLabels> {
        let _t = CommandTimer::start("task_labels");
        self.db.lock().await.task_labels().await
    }

    pub async fn count_undo_points(&self) -> Result<usize> {
        let _t = CommandTimer::start("count_undo_points");
        self.db.lock().await.count_undo_points().await
    }

    pub async fn undo(&self) -> Result<Option<Vec<String>>> {
        let _t = CommandTimer::start("undo");
        self.db.lock().await.undo().await
    }

    pub async fn add_task(&self, params: CreateTaskParams) -> Result<String> {
        let _t = CommandTimer::start("add_task");
        self.db.lock().await.add_task(params).await
    }

    pub async fn set_recurrence_limit(&self, limit: usize) -> Result<()> {
        let _t = CommandTimer::start("set_recurrence_limit");
        self.db.lock().await.set_recurrence_limit(limit).await
    }

    pub async fn validate_taskrc(&self, content: String) -> Result<Vec<ConfigIssue>> {
        Ok(Taskrc::validate(&content))
    }

    pub async fn update_task(&self, uuid_str: String, params: UpdateTaskParams) -> Result<()> {
        let _t = CommandTimer::start("update_task");
        self.db.lock().await.update_task(uuid_str, params).await
    }

    pub async fn complete_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        let _t = CommandTimer::start("complete_tasks");
        self.db.lock().await.complete_tasks(uuid_strs).await
    }

    pub async fn done_task_single(&self, uuid_str: String) -> Result<()> {
        let _t = CommandTimer::start("done_task_single");
        self.db.lock().await.done_task_single(uuid_str).await
    }

    pub async fn done_task_series(&self, uuid_str: String) -> Result<()> {
        let _t = CommandTimer::start("done_task_series");
        self.db.lock().await.done_task_series(uuid_str)
    }

    pub async fn delete_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        let _t = CommandTimer::start("delete_tasks");
        self.db.lock().await.delete_tasks(uuid_strs).await
    }

    pub async fn delete_task_single(&self, uuid_str: String) -> Result<()> {
        let _t = CommandTimer::start("delete_task_single");
        self.db.lock().await.delete_task_single(uuid_str).await
    }

    pub async fn delete_task_series(&self, uuid_str: String) -> Result<()> {
        let _t = CommandTimer::start("delete_task_series");
        self.db.lock().await.delete_task_series(uuid_str).await
    }

    pub async fn start_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        let _t = CommandTimer::start("start_tasks");
        self.db.lock().await.start_tasks(uuid_strs).await
    }

    pub async fn stop_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        let _t = CommandTimer::start("stop_tasks");
        self.db.lock().await.stop_tasks(uuid_strs).await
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
        let db = Arc::clone(&self.db);
        let handle = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            handle.block_on(async move {
                db.lock()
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
        self.db.lock().await.export_tasks(include_deleted).await
    }

    pub async fn import_tasks(&self, json_data: String) -> Result<usize> {
        let _t = CommandTimer::start("import_tasks");
        self.db.lock().await.import_tasks(json_data).await
    }

    pub async fn get_all_config(&self) -> Result<Vec<(String, String)>> {
        Ok(self.db.lock().await.get_all_config())
    }

    pub async fn get_config_value(&self, key: String) -> Result<Option<String>> {
        Ok(self.db.lock().await.get_config_value(key))
    }

    pub async fn set_config_value(&self, key: String, value: String) -> Result<()> {
        let _t = CommandTimer::start("set_config_value");
        self.db.lock().await.set_config_value(key, value)
    }
}
