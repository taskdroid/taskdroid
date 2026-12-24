//! Test helpers for driving the async [`TaskDb`] from synchronous tests.

use crate::db::TaskDb;
use crate::error::Result;
use crate::models::{CreateTaskParams, TaskSnapshot, UpdateTaskParams};
use crate::query::{Query, QueryResult};
use std::future::Future;
use std::ops::{Deref, DerefMut};
use taskchampion::Status as TcStatus;

thread_local! {
    static RUNTIME: tokio::runtime::Runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime");
}

/// Run `future` to completion on this thread's test runtime.
pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    RUNTIME.with(|rt| rt.block_on(future))
}

/// [`TaskDb`] with blocking methods, for the synchronous compat suite.
///
/// The methods mirror `TaskDb`'s async ones; fields and the remaining
/// methods are reached through `Deref`.
pub(crate) struct BlockingTaskDb(pub(crate) TaskDb);

impl Deref for BlockingTaskDb {
    type Target = TaskDb;
    fn deref(&self) -> &TaskDb {
        &self.0
    }
}

impl DerefMut for BlockingTaskDb {
    fn deref_mut(&mut self) -> &mut TaskDb {
        &mut self.0
    }
}

#[allow(dead_code)]
impl BlockingTaskDb {
    pub fn set_recurrence_limit(&mut self, limit: usize) -> Result<()> {
        block_on(self.0.set_recurrence_limit(limit))
    }

    pub fn load_profile(&mut self, directory_path: String) -> Result<()> {
        block_on(self.0.load_profile(directory_path))
    }

    pub fn query_tasks(&mut self, query: Query) -> Result<QueryResult> {
        block_on(self.0.query_tasks(query))
    }

    pub fn get_task(&mut self, uuid_str: String) -> Result<TaskSnapshot> {
        block_on(self.0.get_task(uuid_str))
    }

    pub fn count_undo_points(&mut self) -> Result<usize> {
        block_on(self.0.count_undo_points())
    }

    pub fn undo(&mut self) -> Result<bool> {
        block_on(self.0.undo()).map(|touched| touched.is_some())
    }

    pub fn add_task(&mut self, params: CreateTaskParams) -> Result<String> {
        block_on(self.0.add_task(params))
    }

    pub fn update_task(&mut self, uuid_str: String, params: UpdateTaskParams) -> Result<()> {
        block_on(self.0.update_task(uuid_str, params))
    }

    pub fn delete_tasks(&mut self, uuid_strs: Vec<String>) -> Result<()> {
        block_on(self.0.delete_tasks(uuid_strs))
    }

    pub fn delete_task_single(&mut self, uuid_str: String) -> Result<()> {
        block_on(self.0.delete_task_single(uuid_str))
    }

    pub fn delete_task_series(&mut self, uuid_str: String) -> Result<()> {
        block_on(self.0.delete_task_series(uuid_str))
    }

    pub fn complete_tasks(&mut self, uuid_strs: Vec<String>) -> Result<()> {
        block_on(self.0.complete_tasks(uuid_strs))
    }

    pub fn done_task_single(&mut self, uuid_str: String) -> Result<()> {
        block_on(self.0.done_task_single(uuid_str))
    }

    pub fn start_tasks(&mut self, uuid_strs: Vec<String>) -> Result<()> {
        block_on(self.0.start_tasks(uuid_strs))
    }

    pub fn stop_tasks(&mut self, uuid_strs: Vec<String>) -> Result<()> {
        block_on(self.0.stop_tasks(uuid_strs))
    }

    pub fn sync(
        &mut self,
        url: String,
        client_id: String,
        encryption_secret: String,
    ) -> Result<()> {
        block_on(self.0.sync(url, client_id, encryption_secret))
    }

    pub fn export_tasks(&mut self, include_deleted: bool) -> Result<String> {
        block_on(self.0.export_tasks(include_deleted))
    }

    pub fn import_tasks(&mut self, json_data: String) -> Result<usize> {
        block_on(self.0.import_tasks(json_data))
    }

    pub fn set_status_for_tasks(
        &mut self,
        uuid_strs: Vec<String>,
        status: Option<TcStatus>,
        complete: bool,
    ) -> Result<()> {
        block_on(self.0.set_status_for_tasks(uuid_strs, status, complete))
    }

    pub fn set_active_for_tasks(&mut self, uuid_strs: Vec<String>, active: bool) -> Result<()> {
        block_on(self.0.set_active_for_tasks(uuid_strs, active))
    }
}

/// Compile-time check: `TaskDb`'s futures must be `Send` so callers can run
/// them on multi-threaded runtimes (the Taskdroid app's FRB runtime does).
#[allow(dead_code, clippy::let_underscore_future)]
fn task_db_futures_are_send(
    db: &mut TaskDb,
    query: Query,
    create: CreateTaskParams,
    update: UpdateTaskParams,
) {
    fn send<T: Send>(_: T) {}
    send(db.load_profile(String::new()));
    send(db.query_tasks(query));
    send(db.get_task(String::new()));
    send(db.count_undo_points());
    send(db.undo());
    send(db.add_task(create));
    send(db.update_task(String::new(), update));
    send(db.delete_tasks(Vec::new()));
    send(db.delete_task_single(String::new()));
    send(db.delete_task_series(String::new()));
    send(db.complete_tasks(Vec::new()));
    send(db.done_task_single(String::new()));
    send(db.start_tasks(Vec::new()));
    send(db.stop_tasks(Vec::new()));
    // Not `sync`: TaskChampion's `Server` trait is `?Send`, so that future
    // cannot be `Send` (documented on `TaskDb::sync`).
    send(db.export_tasks(false));
    send(db.import_tasks(String::new()));
    send(db.set_recurrence_limit(1));
}
