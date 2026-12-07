//! Compatibility tests translated from Taskwarrior's test suite.
//!
//! Each `tw_test_*` ports one upstream test method (or `tw-*.test.sh`
//! script), cited by the `// upstream:` comment above it, and goes through
//! the library's public operations. Where the library differs from
//! Taskwarrior the test keeps upstream's expectation and is marked
//! `#[ignore = "FAIL: <reason>"]`; every ignored test fails, for that reason,
//! under `cargo test -p taskwarrior-rs -- --ignored`. Methods with no library
//! operation to call, and CLI-only methods, have no test. Tests with no
//! upstream counterpart are `crate_test_*` in `crate_specific.rs`.

use crate::Result;
use crate::config::Taskrc;
use crate::db::{RecurrenceRule, TaskDb, due_for_index};
use crate::models::{CreateTaskParams, TaskSnapshot, TaskStatus, UdaPair, UpdateTaskParams};
use crate::query_language::{matches_query, task_with};
use crate::utils::{parse_iso8601, task_snapshot_from_task};
use taskchampion::{
    Operations, Replica, Status as TcStatus, StorageConfig, Tag, Uuid,
    chrono::{Datelike, Duration, TimeZone, Utc, Weekday},
};

mod annotate;
mod blocked;
mod caseless;
mod commands;
mod completed;
mod config;
mod configuration;
mod crate_specific;
mod dates;
mod dependencies;
mod edge_cases;
mod feature_recurrence;
mod filter;
mod filter_dates;
mod gc;
mod import_export;
mod pri_sort;
mod purge;
mod recurrence;
mod sorting;
mod task_ops;
mod tw_scripts;
mod udas;
mod undo;
mod unicode;
mod unported;
mod unusual_task;
mod urgency;
mod urgency_inherit;
mod virtual_tags;

// ------------------------------------------------------------------
// Test context: wraps TaskDb so tests read like `task` CLI
// ------------------------------------------------------------------
struct TestContext {
    state: TaskDb,
}

impl TestContext {
    fn new() -> Self {
        let storage = StorageConfig::InMemory
            .into_storage()
            .expect("in-memory storage");
        Self {
            state: TaskDb {
                replica: Some(Replica::new(storage)),
                config: Taskrc::default(),
            },
        }
    }

    /// `task add <desc> [due:due] [recur:recur] [until:until] [wait:wait]`
    fn add(
        &mut self,
        desc: &str,
        due: Option<&str>,
        recur: Option<&str>,
        until: Option<&str>,
        wait: Option<&str>,
    ) -> String {
        self.state
            .add_task(CreateTaskParams {
                description: desc.to_string(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                due: due.map(|s| s.to_string()),
                wait: wait.map(|s| s.to_string()),
                scheduled: None,
                recurrence: recur.map(|s| s.to_string()),
                until: until.map(|s| s.to_string()),
                udas: vec![],
            })
            .expect("add_task must not error")
    }

    /// `task list` - triggers maintenance (GC + recurrence generation)
    fn maintain(&mut self) {
        let limit = self.state.recurrence_limit();
        let replica = self.state.replica.as_mut().expect("replica exists");
        TaskDb::apply_maintenance(replica, limit).expect("maintenance must not error");
    }

    /// All tasks as snapshots.
    fn all_tasks(&mut self) -> Vec<TaskSnapshot> {
        let replica = self.state.replica.as_mut().expect("replica exists");
        replica
            .all_tasks()
            .expect("all_tasks must not error")
            .into_iter()
            .map(|(_, t)| task_snapshot_from_task(t, &self.state.config))
            .collect()
    }

    /// `task N <mods>` - update fields.
    fn update(&mut self, uuid: &str, params: UpdateTaskParams) -> Result<()> {
        self.state.update_task(uuid.to_string(), params)
    }

    /// `task N done` - complete a single task.
    fn done(&mut self, uuid: &str) -> Result<()> {
        self.state.done_task_single(uuid.to_string())
    }

    /// `task N delete` - delete a single task.
    fn delete_single(&mut self, uuid: &str) -> Result<()> {
        self.state.delete_task_single(uuid.to_string())
    }

    /// `task N delete` - delete entire series (template + all children).
    fn delete_series(&mut self, uuid: &str) -> Result<()> {
        self.state.delete_task_series(uuid.to_string())
    }

    /// `task export` - all tasks as JSON, optionally including deleted.
    fn export(&mut self, include_deleted: bool) -> Result<String> {
        self.state.export_tasks(include_deleted)
    }

    /// `task import` - import a JSON payload, returning the imported count.
    fn import(&mut self, json: &str) -> Result<usize> {
        self.state.import_tasks(json.to_string())
    }

    /// `task _get N.field` - fetch and inspect one task.
    fn get(&mut self, uuid: &str) -> TaskSnapshot {
        self.state
            .get_task(uuid.to_string())
            .expect("task must exist")
    }

    /// Pending children of a template (parent_uuid match).
    fn pending_children(&mut self, parent_uuid: &str) -> Vec<TaskSnapshot> {
        self.all_tasks()
            .into_iter()
            .filter(|t| {
                t.core.parent_uuid.as_deref() == Some(parent_uuid)
                    && t.core.status == TaskStatus::Pending
            })
            .collect()
    }

    /// Reliable future date string for tests.
    fn due_rfc(&self, days_from_now: i64) -> String {
        (Utc::now() + Duration::days(days_from_now)).to_rfc3339()
    }

    /// Good default due for recurring tasks (far enough in the future).
    fn future_due(&self) -> String {
        self.due_rfc(30)
    }
}

/// Filter out taskchampion virtual tags (all-uppercase, e.g. PENDING, UNBLOCKED).
fn user_tags(tags: &[String]) -> Vec<&str> {
    let mut t: Vec<&str> = tags
        .iter()
        .map(|s| s.as_str())
        .filter(|s| s.chars().any(char::is_lowercase))
        .collect();
    t.sort();
    t
}

fn empty_params() -> CreateTaskParams {
    CreateTaskParams {
        description: String::new(),
        status: TaskStatus::Pending,
        project: None,
        priority: None,
        tags: vec![],
        due: None,
        wait: None,
        scheduled: None,
        recurrence: None,
        until: None,
        udas: vec![],
    }
}

fn empty_update() -> UpdateTaskParams {
    UpdateTaskParams {
        description: None,
        status: None,
        project: None,
        priority: None,
        due: None,
        wait: None,
        scheduled: None,
        recurrence: None,
        until: None,
        add_tags: vec![],
        remove_tags: vec![],
        add_annotation: None,
        remove_annotations: vec![],
        add_depends: vec![],
        remove_depends: vec![],
        start: None,
        set_udas: vec![],
    }
}
