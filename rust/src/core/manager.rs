//! Async worker wrapper around [`TaskDb`].
//!
//! Flutter's API is asynchronous while TaskChampion access is synchronous, so
//! this module owns a worker thread and a command channel. The Taskwarrior
//! domain logic itself lives in the `taskwarrior-rs` crate.

use super::tls;
use super::{
    ConfigIssue, CreateTaskParams, Pagination, Query, QueryResult, Result, TaskDb, TaskError,
    TaskFilter, TaskSnapshot, Taskrc, UpdateTaskParams,
};
use std::sync::Mutex;
use std::thread::{self, JoinHandle};
use tokio::sync::{mpsc, oneshot};
use tracing::{debug, info, warn};

const WORKER_QUEUE_CAPACITY: usize = 256;

type WorkerReply<T> = oneshot::Sender<Result<T>>;

enum WorkerCommand {
    LoadProfile {
        directory_path: String,
        reply: WorkerReply<()>,
    },
    QueryTasks {
        query: Query,
        reply: WorkerReply<QueryResult>,
    },
    GetTask {
        uuid_str: String,
        reply: WorkerReply<TaskSnapshot>,
    },
    CountUndoPoints {
        reply: WorkerReply<usize>,
    },
    Undo {
        reply: WorkerReply<bool>,
    },
    AddTask {
        params: CreateTaskParams,
        reply: WorkerReply<String>,
    },
    SetRecurrenceLimit {
        limit: usize,
        reply: WorkerReply<()>,
    },
    UpdateTask {
        uuid_str: String,
        params: UpdateTaskParams,
        reply: WorkerReply<()>,
    },
    DeleteTasks {
        uuid_strs: Vec<String>,
        reply: WorkerReply<()>,
    },
    DeleteTaskSingle {
        uuid_str: String,
        reply: WorkerReply<()>,
    },
    DeleteTaskSeries {
        uuid_str: String,
        reply: WorkerReply<()>,
    },
    CompleteTasks {
        uuid_strs: Vec<String>,
        reply: WorkerReply<()>,
    },
    DoneTaskSingle {
        uuid_str: String,
        reply: WorkerReply<()>,
    },
    DoneTaskSeries {
        uuid_str: String,
        reply: WorkerReply<()>,
    },
    StartTasks {
        uuid_strs: Vec<String>,
        reply: WorkerReply<()>,
    },
    StopTasks {
        uuid_strs: Vec<String>,
        reply: WorkerReply<()>,
    },
    Sync {
        url: String,
        client_id: String,
        encryption_secret: String,
        reply: WorkerReply<()>,
    },
    ExportTasks {
        include_deleted: bool,
        reply: WorkerReply<String>,
    },
    ImportTasks {
        json_data: String,
        reply: WorkerReply<usize>,
    },
    GetAllConfig {
        reply: WorkerReply<Vec<(String, String)>>,
    },
    GetConfigValue {
        key: String,
        reply: WorkerReply<Option<String>>,
    },
    SetConfigValue {
        key: String,
        value: String,
        reply: WorkerReply<()>,
    },
    Shutdown,
}

impl WorkerCommand {
    fn kind(&self) -> &'static str {
        match self {
            Self::LoadProfile { .. } => "load_profile",
            Self::QueryTasks { .. } => "query_tasks",
            Self::GetTask { .. } => "get_task",
            Self::CountUndoPoints { .. } => "count_undo_points",
            Self::Undo { .. } => "undo",
            Self::AddTask { .. } => "add_task",
            Self::SetRecurrenceLimit { .. } => "set_recurrence_limit",
            Self::UpdateTask { .. } => "update_task",
            Self::DeleteTasks { .. } => "delete_tasks",
            Self::DeleteTaskSingle { .. } => "delete_task_single",
            Self::DeleteTaskSeries { .. } => "delete_task_series",
            Self::CompleteTasks { .. } => "complete_tasks",
            Self::DoneTaskSingle { .. } => "done_task_single",
            Self::DoneTaskSeries { .. } => "done_task_series",
            Self::StartTasks { .. } => "start_tasks",
            Self::StopTasks { .. } => "stop_tasks",
            Self::Sync { .. } => "sync",
            Self::ExportTasks { .. } => "export_tasks",
            Self::ImportTasks { .. } => "import_tasks",
            Self::GetAllConfig { .. } => "get_all_config",
            Self::GetConfigValue { .. } => "get_config_value",
            Self::SetConfigValue { .. } => "set_config_value",
            Self::Shutdown => "shutdown",
        }
    }

    fn is_slow(&self) -> bool {
        matches!(
            self,
            Self::Sync { .. } | Self::ImportTasks { .. } | Self::ExportTasks { .. }
        )
    }
}
fn worker_loop(mut receiver: mpsc::Receiver<WorkerCommand>) {
    let mut state = TaskDb::new();
    while let Some(command) = receiver.blocking_recv() {
        let kind = command.kind();
        let is_slow = command.is_slow();
        let started_at = std::time::Instant::now();
        debug!(command = kind, slow = is_slow, "worker started command");

        let should_break = match command {
            WorkerCommand::LoadProfile {
                directory_path,
                reply,
            } => {
                let _ = reply.send(state.load_profile(directory_path));
                false
            }
            WorkerCommand::QueryTasks { query, reply } => {
                let _ = reply.send(state.query_tasks(query));
                false
            }
            WorkerCommand::GetTask { uuid_str, reply } => {
                let _ = reply.send(state.get_task(uuid_str));
                false
            }
            WorkerCommand::CountUndoPoints { reply } => {
                let _ = reply.send(state.count_undo_points());
                false
            }
            WorkerCommand::Undo { reply } => {
                let _ = reply.send(state.undo());
                false
            }
            WorkerCommand::AddTask { params, reply } => {
                let _ = reply.send(state.add_task(params));
                false
            }
            WorkerCommand::SetRecurrenceLimit { limit, reply } => {
                let _ = reply.send(state.set_recurrence_limit(limit));
                false
            }
            WorkerCommand::UpdateTask {
                uuid_str,
                params,
                reply,
            } => {
                let _ = reply.send(state.update_task(uuid_str, params));
                false
            }
            WorkerCommand::DeleteTasks { uuid_strs, reply } => {
                let _ = reply.send(state.delete_tasks(uuid_strs));
                false
            }
            WorkerCommand::DeleteTaskSingle { uuid_str, reply } => {
                let _ = reply.send(state.delete_task_single(uuid_str));
                false
            }
            WorkerCommand::DeleteTaskSeries { uuid_str, reply } => {
                let _ = reply.send(state.delete_task_series(uuid_str));
                false
            }
            WorkerCommand::CompleteTasks { uuid_strs, reply } => {
                let _ = reply.send(state.complete_tasks(uuid_strs));
                false
            }
            WorkerCommand::DoneTaskSingle { uuid_str, reply } => {
                let _ = reply.send(state.done_task_single(uuid_str));
                false
            }
            WorkerCommand::DoneTaskSeries { uuid_str, reply } => {
                let _ = reply.send(state.done_task_series(uuid_str));
                false
            }
            WorkerCommand::StartTasks { uuid_strs, reply } => {
                let _ = reply.send(state.start_tasks(uuid_strs));
                false
            }
            WorkerCommand::StopTasks { uuid_strs, reply } => {
                let _ = reply.send(state.stop_tasks(uuid_strs));
                false
            }
            WorkerCommand::Sync {
                url,
                client_id,
                encryption_secret,
                reply,
            } => {
                let _ = reply.send(state.sync(url, client_id, encryption_secret));
                false
            }
            WorkerCommand::ExportTasks {
                include_deleted,
                reply,
            } => {
                let _ = reply.send(state.export_tasks(include_deleted));
                false
            }
            WorkerCommand::ImportTasks { json_data, reply } => {
                let _ = reply.send(state.import_tasks(json_data));
                false
            }
            WorkerCommand::GetAllConfig { reply } => {
                let _ = reply.send(Ok(state.get_all_config()));
                false
            }
            WorkerCommand::GetConfigValue { key, reply } => {
                let _ = reply.send(Ok(state.get_config_value(key)));
                false
            }
            WorkerCommand::SetConfigValue { key, value, reply } => {
                let _ = reply.send(state.set_config_value(key, value));
                false
            }
            WorkerCommand::Shutdown => {
                info!("worker received shutdown");
                true
            }
        };

        if should_break {
            break;
        }

        let elapsed_ms = started_at.elapsed().as_millis();
        if is_slow {
            info!(command = kind, elapsed_ms, "worker completed slow command");
        } else {
            debug!(command = kind, elapsed_ms, "worker completed command");
        }
    }
}

/// async task engine that owns TaskChampion access on a single worker thread
pub struct TaskManager {
    sender: mpsc::Sender<WorkerCommand>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl TaskManager {
    /// creates a new engine handle
    pub fn new() -> Self {
        tls::ensure_init();
        let (sender, receiver) = mpsc::channel(WORKER_QUEUE_CAPACITY);
        let worker = thread::Builder::new()
            .name("taskdroid-task-worker".to_string())
            .spawn(move || worker_loop(receiver))
            .expect("failed to spawn taskdroid task worker");
        Self {
            sender,
            worker: Mutex::new(Some(worker)),
        }
    }

    async fn request<T>(
        &self,
        make_command: impl FnOnce(WorkerReply<T>) -> WorkerCommand,
    ) -> Result<T> {
        let (reply_tx, reply_rx) = oneshot::channel();
        let command = make_command(reply_tx);
        let kind = command.kind();
        let remaining_capacity = self.sender.capacity();
        debug!(
            command = kind,
            remaining_capacity, "enqueueing worker command"
        );
        self.sender
            .send(command)
            .await
            .map_err(|_| TaskError::busy("Task worker is unavailable"))?;
        reply_rx
            .await
            .map_err(|_| TaskError::internal("Task worker dropped the response".to_string()))?
    }

    /// loads or creates the profile-backed TaskChampion db
    pub async fn load_profile(&self, directory_path: String) -> Result<()> {
        self.request(|reply| WorkerCommand::LoadProfile {
            directory_path,
            reply,
        })
        .await
    }

    /// executes the query contract
    pub async fn query_tasks(&self, query: Query) -> Result<QueryResult> {
        self.request(|reply| WorkerCommand::QueryTasks { query, reply })
            .await
    }

    /// compatibility wrapper for the app's current list api
    pub async fn list_tasks(
        &self,
        filter: TaskFilter,
        pagination: Pagination,
    ) -> Result<QueryResult> {
        self.query_tasks(Query::from_filter(
            filter,
            pagination.offset,
            pagination.limit,
        ))
        .await
    }

    pub async fn get_task(&self, uuid_str: String) -> Result<TaskSnapshot> {
        self.request(|reply| WorkerCommand::GetTask { uuid_str, reply })
            .await
    }

    pub async fn count_undo_points(&self) -> Result<usize> {
        self.request(|reply| WorkerCommand::CountUndoPoints { reply })
            .await
    }

    pub async fn undo(&self) -> Result<bool> {
        self.request(|reply| WorkerCommand::Undo { reply }).await
    }

    pub async fn add_task(&self, params: CreateTaskParams) -> Result<String> {
        self.request(|reply| WorkerCommand::AddTask { params, reply })
            .await
    }

    pub async fn set_recurrence_limit(&self, limit: usize) -> Result<()> {
        self.request(|reply| WorkerCommand::SetRecurrenceLimit { limit, reply })
            .await
    }

    pub async fn validate_taskrc(&self, content: String) -> Result<Vec<ConfigIssue>> {
        Ok(Taskrc::validate(&content))
    }

    pub async fn update_task(&self, uuid_str: String, params: UpdateTaskParams) -> Result<()> {
        self.request(|reply| WorkerCommand::UpdateTask {
            uuid_str,
            params,
            reply,
        })
        .await
    }

    pub async fn complete_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        self.request(|reply| WorkerCommand::CompleteTasks { uuid_strs, reply })
            .await
    }

    pub async fn done_task_single(&self, uuid_str: String) -> Result<()> {
        self.request(|reply| WorkerCommand::DoneTaskSingle { uuid_str, reply })
            .await
    }

    pub async fn done_task_series(&self, uuid_str: String) -> Result<()> {
        self.request(|reply| WorkerCommand::DoneTaskSeries { uuid_str, reply })
            .await
    }

    pub async fn delete_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        self.request(|reply| WorkerCommand::DeleteTasks { uuid_strs, reply })
            .await
    }

    pub async fn delete_task_single(&self, uuid_str: String) -> Result<()> {
        self.request(|reply| WorkerCommand::DeleteTaskSingle { uuid_str, reply })
            .await
    }

    pub async fn delete_task_series(&self, uuid_str: String) -> Result<()> {
        self.request(|reply| WorkerCommand::DeleteTaskSeries { uuid_str, reply })
            .await
    }

    pub async fn start_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        self.request(|reply| WorkerCommand::StartTasks { uuid_strs, reply })
            .await
    }

    pub async fn stop_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        self.request(|reply| WorkerCommand::StopTasks { uuid_strs, reply })
            .await
    }

    /// compatibility wrapper retaining the app's current naming
    pub async fn done_tasks(&self, uuid_strs: Vec<String>) -> Result<()> {
        self.complete_tasks(uuid_strs).await
    }

    pub async fn sync(
        &self,
        url: String,
        client_id: String,
        encryption_secret: String,
    ) -> Result<()> {
        self.request(|reply| WorkerCommand::Sync {
            url,
            client_id,
            encryption_secret,
            reply,
        })
        .await
    }

    pub async fn export_tasks(&self, include_deleted: bool) -> Result<String> {
        self.request(|reply| WorkerCommand::ExportTasks {
            include_deleted,
            reply,
        })
        .await
    }

    pub async fn import_tasks(&self, json_data: String) -> Result<usize> {
        self.request(|reply| WorkerCommand::ImportTasks { json_data, reply })
            .await
    }

    pub async fn get_all_config(&self) -> Result<Vec<(String, String)>> {
        self.request(|reply| WorkerCommand::GetAllConfig { reply })
            .await
    }

    pub async fn get_config_value(&self, key: String) -> Result<Option<String>> {
        self.request(|reply| WorkerCommand::GetConfigValue { key, reply })
            .await
    }

    pub async fn set_config_value(&self, key: String, value: String) -> Result<()> {
        self.request(|reply| WorkerCommand::SetConfigValue { key, value, reply })
            .await
    }
}

impl Drop for TaskManager {
    fn drop(&mut self) {
        match self.sender.try_send(WorkerCommand::Shutdown) {
            Ok(()) => debug!("queued worker shutdown"),
            Err(mpsc::error::TrySendError::Full(_)) => {
                warn!("task worker queue is full during drop; detaching worker thread")
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                debug!("task worker already closed during drop")
            }
        }
        if let Ok(mut worker) = self.worker.lock() {
            if let Some(handle) = worker.take() {
                drop(handle);
            }
        }
    }
}
