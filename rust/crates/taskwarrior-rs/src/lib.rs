//! Taskwarrior semantics on top of [TaskChampion][taskchampion].
//!
//! TaskChampion stores and synchronises tasks but deliberately leaves
//! Taskwarrior's behaviour to its callers. This crate provides that layer:
//!
//! - **taskrc config** — parsing, defaults, validation, typed getters.
//! - **Urgency** — the Taskwarrior urgency formula, including the configurable
//!   coefficients and dependency inheritance.
//! - **Recurrence** — period parsing, next-due calculation, instance
//!   generation, `until` expiry and series maintenance.
//! - **Virtual tags** — `+DUE`, `+OVERDUE`, `+READY`, `+BLOCKED`, and friends.
//! - **Filter language** — Taskwarrior's query syntax, including attribute
//!   modifiers, date expressions, and the `and`/`or`/`xor` operators.
//! - **TW3 JSON** — Taskwarrior-compatible export and import.
//! - **Undo** — undo-point counting and reversal through the replica.
//!
//! [`TaskDb`] bundles these into an async handle over a
//! [`taskchampion::Replica`]. It does not bring a runtime: callers drive its
//! futures on their own. Sync needs a Tokio runtime, because TaskChampion's
//! HTTP client does.
//!
//! # What this crate deliberately does not do
//!
//! Storage and sync are TaskChampion's job. This crate does not implement a
//! storage backend, the sync protocol, server authentication, or encryption;
//! it only delegates to the replica it is given. It also contains no Flutter
//! or Android-specific code, and no async runtime, so it can be reused outside
//! the Taskdroid app.
//!
//! # Status
//!
//! Version 0.0.1, unpublished, and extracted from the Taskdroid app as a
//! behaviour-preserving move. The API is not stable yet.
//!
//! # Example
//!
//! ```
//! use taskwarrior_rs::{CreateTaskParams, Query, Replica, Storage, TaskDb, TaskFilter, TaskStatus};
//!
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() {
//! let mut db = TaskDb::new();
//! db.replica = Some(Replica::new(Storage::in_memory()));
//! db.add_task(CreateTaskParams {
//!     description: "Buy milk".to_string(),
//!     status: TaskStatus::Pending,
//!     project: None,
//!     priority: None,
//!     tags: Vec::new(),
//!     due: None,
//!     wait: None,
//!     scheduled: None,
//!     recurrence: None,
//!     until: None,
//!     udas: Vec::new(),
//! })
//! .await
//! .unwrap();
//!
//! let filter = TaskFilter {
//!     status: None,
//!     project: None,
//!     tags: Vec::new(),
//!     search_term: None,
//! };
//! let page = db
//!     .query_tasks(Query::from_filter(filter, 0, 100))
//!     .await
//!     .unwrap();
//! assert_eq!(page.total, 1);
//! assert_eq!(page.tasks[0].core.description, "Buy milk");
//! # }
//! ```
//!
//! [taskchampion]: https://crates.io/crates/taskchampion

pub mod config;
pub mod db;
pub mod error;
pub mod models;
pub mod query;
pub mod query_language;
pub mod replica;
pub mod tw_json;
pub mod utils;

#[cfg(test)]
mod compat;
#[cfg(test)]
mod test_support;

pub use config::{ConfigIssue, IssueKind, Taskrc};
pub use db::TaskDb;
pub use error::{Result, TaskError};
pub use models::{
    CreateTaskParams, TaskAnnotation, TaskComputed, TaskCore, TaskSnapshot, TaskStatus, UdaPair,
    UpdateTaskParams,
};
pub use query::{
    Pagination, Query, QueryResult, QueueLimits, QueuePages, SortField, SortSpec, TaskFilter,
    TaskLabels, TaskQueue,
};
pub use replica::{Replica, Storage};
