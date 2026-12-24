//! Synchronous Taskwarrior domain logic on top of a TaskChampion replica.
//!
//! [`TaskDb`] owns a [`Replica`] and a [`Taskrc`], and implements the
//! Taskwarrior behaviour that TaskChampion itself does not: recurrence
//! generation and expiry, taskrc-driven urgency, maintenance, filtering,
//! sorting, and JSON import/export.

use crate::config::Taskrc;
use crate::error::{Result, TaskError};
use crate::models::{CreateTaskParams, TaskSnapshot, TaskStatus, UpdateTaskParams};
use crate::query::{
    Query, QueryResult, QueueLimits, QueuePages, SortField, SortSpec, TaskFilter, TaskLabels,
    TaskQueue,
};
use crate::query_language::{CompiledQuery, is_waiting_at};
use crate::replica::{Replica, Storage};
use crate::tw_json;
use crate::utils::{
    calculate_urgency_with_inheritance, is_virtual_tag_name, map_tc_to_status, parse_date_opt,
    parse_date_opt_str_strict, parse_date_opt_strict, parse_iso8601,
    task_snapshot_from_task_with_urgency,
};
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::error::Error as StdError;
use std::path::PathBuf;
use std::str::FromStr;
use taskchampion::{
    Annotation, Operation, Operations, Server, ServerConfig, Status as TcStatus, Tag, Uuid,
    chrono::{DateTime, Datelike, Duration, NaiveDate, Utc, Weekday},
};
use tracing::{debug, info, warn};

type TaskMap = HashMap<Uuid, taskchampion::Task>;

/// A task that matched a query, with the urgency it is sorted by.
struct RankedTask<'a> {
    task: &'a taskchampion::Task,
    urgency: f32,
}

/// A synchronous handle to a TaskChampion replica plus its Taskwarrior config.
///
/// The type is deliberately synchronous: callers that need async or
/// thread-confined access (such as the Flutter app) wrap it in their own
/// worker.
pub struct TaskDb {
    pub replica: Option<Replica>,
    pub config: Taskrc,
}

impl Default for TaskDb {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskDb {
    pub fn new() -> Self {
        Self {
            replica: None,
            config: Taskrc::default(),
        }
    }

    pub fn recurrence_limit(&self) -> usize {
        self.config.get_int("recurrence.limit", 1).clamp(0, 128) as usize
    }

    pub async fn set_recurrence_limit(&mut self, limit: usize) -> Result<()> {
        let limit = limit.min(128);
        self.config.set("recurrence.limit", &limit.to_string());
        if self.config.has_file() {
            self.config.save()?;
        }
        if let Some(replica) = self.replica.as_mut() {
            Self::apply_maintenance(replica, limit).await?;
        }
        Ok(())
    }

    pub fn replica_mut(&mut self) -> Result<&mut Replica> {
        self.replica
            .as_mut()
            .ok_or_else(|| TaskError::conflict("Profile not loaded"))
    }

    pub async fn load_profile(&mut self, directory_path: String) -> Result<()> {
        let dir = PathBuf::from(&directory_path);

        std::fs::create_dir_all(&dir)
            .map_err(|e| TaskError::storage(format!("Failed to create profile directory: {e}")))?;

        // Open taskchampion storage
        let taskdb_dir = dir.join("taskdb");
        let storage = Storage::sqlite(
            taskdb_dir,
            taskchampion::storage::AccessMode::ReadWrite,
            true,
        )
        .await
        .map_err(|e| TaskError::storage(format!("Storage error: {e}")))?;

        self.replica = Some(Replica::new(storage));

        // Load taskrc config from disk (if it exists); defaults are always
        // built into the in-memory config and only user overrides are persisted.
        let taskrc_path = dir.join("taskrc");
        if taskrc_path.exists() {
            let mut file_config = Taskrc::new();
            file_config.load_defaults();
            file_config
                .parse_file(&taskrc_path)
                .map_err(|e| TaskError::storage(format!("Failed to parse taskrc: {e}")))?;
            self.config = file_config;
        } else {
            self.config = Taskrc::default();
            self.config.set_file_path(taskrc_path);
        }

        Ok(())
    }

    pub async fn query_tasks(&mut self, query: Query) -> Result<QueryResult> {
        self.run_query(query, None).await
    }

    /// Like [`Self::query_tasks`], but only for the pending tasks in `queue`.
    pub async fn query_queue(&mut self, query: Query, queue: TaskQueue) -> Result<QueryResult> {
        self.run_query(query, Some(queue)).await
    }

    async fn run_query(&mut self, query: Query, queue: Option<TaskQueue>) -> Result<QueryResult> {
        let started_at = std::time::Instant::now();
        let tasks = self.load_maintained_tasks().await?;
        let now = Utc::now();
        let mut ranked = self.matching_tasks(&tasks, &query.filter, now);
        if let Some(queue) = queue {
            ranked.retain(|ranked| queue_of(ranked.task, now) == Some(queue));
        }
        sort_ranked(&mut ranked, query.sort.field, query.sort.descending);

        let result = ranked_page(&ranked, query.pagination.offset, query.pagination.limit);

        debug!(
            command = "query_tasks",
            total = result.total,
            elapsed_ms = started_at.elapsed().as_millis(),
            "completed task query"
        );

        Ok(result)
    }

    /// The most urgent pending tasks of every queue, from one read.
    pub async fn query_queues(
        &mut self,
        filter: TaskFilter,
        limits: QueueLimits,
    ) -> Result<QueuePages> {
        let tasks = self.load_maintained_tasks().await?;
        let now = Utc::now();
        let mut ranked = self.matching_tasks(&tasks, &filter, now);
        let sort = SortSpec::default();
        sort_ranked(&mut ranked, sort.field, sort.descending);

        let (mut ready, mut waiting, mut scheduled) = (Vec::new(), Vec::new(), Vec::new());
        for ranked in ranked {
            match queue_of(ranked.task, now) {
                Some(TaskQueue::Ready) => ready.push(ranked),
                Some(TaskQueue::Waiting) => waiting.push(ranked),
                Some(TaskQueue::Scheduled) => scheduled.push(ranked),
                None => {}
            }
        }
        Ok(QueuePages {
            ready: ranked_page(&ready, 0, limits.ready),
            waiting: ranked_page(&waiting, 0, limits.waiting),
            scheduled: ranked_page(&scheduled, 0, limits.scheduled),
        })
    }

    pub async fn get_task(&mut self, uuid_str: String) -> Result<TaskSnapshot> {
        let uuid = parse_uuid(&uuid_str)?;
        let tasks = self.load_maintained_tasks().await?;
        let task = tasks
            .get(&uuid)
            .ok_or_else(|| TaskError::not_found(format!("Task `{uuid_str}` not found")))?;
        let urgency = calculate_urgency_with_inheritance(task, Utc::now(), &self.config, &tasks);
        Ok(task_snapshot_from_task_with_urgency(task, urgency))
    }

    /// Like [`Self::get_task`] for several tasks with one read. Unknown and
    /// invalid UUIDs are left out of the result.
    pub async fn get_tasks(&mut self, uuid_strs: Vec<String>) -> Result<Vec<TaskSnapshot>> {
        let tasks = self.load_maintained_tasks().await?;
        let now = Utc::now();
        Ok(uuid_strs
            .iter()
            .filter_map(|uuid| tasks.get(&Uuid::from_str(uuid).ok()?))
            .map(|task| {
                let urgency = calculate_urgency_with_inheritance(task, now, &self.config, &tasks);
                task_snapshot_from_task_with_urgency(task, urgency)
            })
            .collect())
    }

    /// The tags and projects of every task, completed and deleted included.
    pub async fn task_labels(&mut self) -> Result<TaskLabels> {
        // Raw task data: labels do not need the dependency map that building
        // full tasks costs.
        let tasks = self
            .replica_mut()?
            .all_task_data()
            .await
            .map_err(|e| TaskError::storage(format!("Failed to fetch tasks: {e}")))?;
        let mut tags = BTreeSet::new();
        let mut projects = BTreeSet::new();
        for (key, value) in tasks.values().flat_map(|task| task.iter()) {
            if let Some(tag) = key.strip_prefix("tag_") {
                if !tag.is_empty() && !is_virtual_tag_name(tag) {
                    tags.insert(tag);
                }
            } else if key == "project" && !value.is_empty() {
                projects.insert(value.as_str());
            }
        }
        Ok(TaskLabels {
            tags: tags.into_iter().map(str::to_string).collect(),
            projects: projects.into_iter().map(str::to_string).collect(),
        })
    }

    /// Runs maintenance and returns every task as it stands afterwards.
    async fn load_maintained_tasks(&mut self) -> Result<TaskMap> {
        let recurrence_limit = self.recurrence_limit();
        maintain_and_load(self.replica_mut()?, recurrence_limit).await
    }

    /// The tasks that pass `filter`, with their urgency, in no particular order.
    fn matching_tasks<'a>(
        &self,
        tasks: &'a TaskMap,
        filter: &TaskFilter,
        now: DateTime<Utc>,
    ) -> Vec<RankedTask<'a>> {
        let search = filter.search_term.as_deref().map(CompiledQuery::new);
        tasks
            .values()
            .filter(|task| matches_filter(task, filter, search.as_ref(), now, &self.config))
            .map(|task| RankedTask {
                task,
                urgency: calculate_urgency_with_inheritance(task, now, &self.config, tasks),
            })
            .collect()
    }

    pub async fn count_undo_points(&mut self) -> Result<usize> {
        let replica = self.replica_mut()?;
        replica
            .num_undo_points()
            .await
            .map_err(|e| TaskError::storage(format!("Failed to count undo points: {e}")))
    }

    /// Reverts the changes since the last undo point. Returns the UUIDs of the
    /// tasks they touched, or `None` when there was nothing to undo.
    pub async fn undo(&mut self) -> Result<Option<Vec<String>>> {
        let replica = self.replica_mut()?;
        let undo_ops = replica
            .get_undo_operations()
            .await
            .map_err(|e| TaskError::storage(format!("Failed to get undo operations: {e}")))?;
        if undo_ops.is_empty() {
            return Ok(None);
        }
        let touched: BTreeSet<Uuid> = undo_ops.iter().filter_map(Operation::get_uuid).collect();
        replica
            .commit_reversed_operations(undo_ops)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to apply undo operations: {e}")))?;
        Ok(Some(touched.iter().map(Uuid::to_string).collect()))
    }

    pub async fn add_task(&mut self, params: CreateTaskParams) -> Result<String> {
        let recurrence_limit = self.recurrence_limit();
        let replica = self.replica_mut()?;
        let mut ops = Operations::new();
        ops.push(Operation::UndoPoint);
        let recurrence = normalize_recurrence(params.recurrence);

        if recurrence.is_some() && params.due.is_none() {
            return Err(TaskError::invalid_input(
                "Recurring tasks require a due date",
            ));
        }

        if let Some(rule) = recurrence.as_deref() {
            if parse_recurrence_rule(rule).is_none() {
                return Err(TaskError::invalid_input(format!(
                    "Unsupported recurrence rule: {rule}"
                )));
            }
        }

        let status = if recurrence.is_some() {
            TaskStatus::Recurring
        } else if matches!(params.status, TaskStatus::Recurring) {
            return Err(TaskError::invalid_input(
                "Recurring tasks require a recurrence rule",
            ));
        } else {
            params.status
        };

        let uuid = Uuid::new_v4();
        let mut task = replica
            .create_task(uuid, &mut ops)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to create task: {e}")))?;

        task.set_description(params.description, &mut ops)
            .map_err(|e| TaskError::invalid_input(format!("Invalid description: {e}")))?;
        task.set_status(status.into(), &mut ops)
            .map_err(|e| TaskError::invalid_input(format!("Invalid status: {e}")))?;
        task.set_entry(Some(Utc::now()), &mut ops)
            .map_err(|e| TaskError::storage(format!("Failed to set entry: {e}")))?;

        if let Some(project) = params.project {
            task.set_value("project", Some(project), &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid project: {e}")))?;
        }
        if let Some(priority) = params.priority {
            task.set_priority(priority, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid priority: {e}")))?;
        }
        for tag in params.tags {
            let parsed = Tag::from_str(&tag)
                .map_err(|e| TaskError::invalid_input(format!("Invalid tag `{tag}`: {e}")))?;
            task.add_tag(&parsed, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Failed to add tag `{tag}`: {e}")))?;
        }
        if let Some(due) = params.due {
            task.set_due(parse_date_opt_strict(&due)?, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid due date: {e}")))?;
        }
        if let Some(wait) = params.wait {
            task.set_wait(parse_date_opt_strict(&wait)?, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid wait date: {e}")))?;
        }
        if let Some(scheduled) = params.scheduled {
            let sched_value = parse_date_opt_str_strict(&scheduled)?;
            task.set_value("scheduled", sched_value, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid scheduled date: {e}")))?;
            task.set_value("sched", None::<String>, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid scheduled date: {e}")))?;
        }
        task.set_value("recur", recurrence, &mut ops)
            .map_err(|e| TaskError::invalid_input(format!("Invalid recurrence: {e}")))?;
        if let Some(until) = params.until {
            task.set_value("until", parse_date_opt_str_strict(&until)?, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid until date: {e}")))?;
        }
        for uda in params.udas {
            task.set_user_defined_attribute(uda.key, uda.value, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid UDA: {e}")))?;
        }

        replica
            .commit_operations(ops)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to save task: {e}")))?;
        Self::apply_maintenance(replica, recurrence_limit).await?;
        Ok(uuid.to_string())
    }

    pub async fn update_task(&mut self, uuid_str: String, params: UpdateTaskParams) -> Result<()> {
        let uuid = parse_uuid(&uuid_str)?;
        let recurrence_limit = self.recurrence_limit();
        let replica = self.replica_mut()?;
        let original_task = replica
            .get_task(uuid)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to fetch task: {e}")))?
            .ok_or_else(|| TaskError::not_found(format!("Task `{uuid_str}` not found")))?;
        let original_status = original_task.get_status();
        let original_had_recur = original_task.get_value("recur").is_some();
        let original_had_due = original_task.get_due().is_some();
        let original_parent = original_task.get_value("parent").map(str::to_string);
        let mut ops = Operations::new();
        ops.push(Operation::UndoPoint);
        let mut task = original_task;

        if let Some(description) = params.description {
            task.set_description(description, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid description: {e}")))?;
        }
        if let Some(status) = params.status {
            task.set_status(status.into(), &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid status: {e}")))?;
        }
        if let Some(project) = params.project {
            let value = if project.is_empty() {
                None
            } else {
                Some(project)
            };
            task.set_value("project", value, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid project: {e}")))?;
        }
        if let Some(priority) = params.priority {
            task.set_priority(priority, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid priority: {e}")))?;
        }
        for tag in params.add_tags {
            let parsed = Tag::from_str(&tag)
                .map_err(|e| TaskError::invalid_input(format!("Invalid tag `{tag}`: {e}")))?;
            task.add_tag(&parsed, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Failed to add tag `{tag}`: {e}")))?;
        }
        for tag in params.remove_tags {
            let parsed = Tag::from_str(&tag)
                .map_err(|e| TaskError::invalid_input(format!("Invalid tag `{tag}`: {e}")))?;
            task.remove_tag(&parsed, &mut ops).map_err(|e| {
                TaskError::invalid_input(format!("Failed to remove tag `{tag}`: {e}"))
            })?;
        }
        if let Some(note) = params.add_annotation {
            task.add_annotation(
                Annotation {
                    entry: Utc::now(),
                    description: note,
                },
                &mut ops,
            )
            .map_err(|e| TaskError::invalid_input(format!("Failed to add annotation: {e}")))?;
        }
        for entry_str in params.remove_annotations {
            if let Ok(entry) = parse_iso8601(&entry_str) {
                task.remove_annotation(entry, &mut ops).map_err(|e| {
                    TaskError::invalid_input(format!("Failed to remove annotation: {e}"))
                })?;
            } else {
                warn!(command = "update_task", entry = %entry_str, "ignored invalid annotation entry");
            }
        }
        let has_due_after_update = params
            .due
            .as_ref()
            .map(|due| !due.is_empty())
            .unwrap_or_else(|| task.get_due().is_some());

        if let Some(due) = params.due {
            task.set_due(parse_date_opt_strict(&due)?, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid due date: {e}")))?;
        }
        if let Some(wait) = params.wait {
            task.set_wait(parse_date_opt_strict(&wait)?, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid wait date: {e}")))?;
        }
        if let Some(scheduled) = params.scheduled {
            let sched_value = parse_date_opt_str_strict(&scheduled)?;
            task.set_value("scheduled", sched_value, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid scheduled date: {e}")))?;
            task.set_value("sched", None::<String>, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid scheduled date: {e}")))?;
        }
        if let Some(recurrence) = params.recurrence {
            let normalized = normalize_recurrence(Some(recurrence));

            if original_had_recur
                && normalized.is_none()
                && (original_status == TcStatus::Recurring || original_parent.is_some())
            {
                return Err(TaskError::invalid_input(
                    "You cannot remove the recurrence from a recurring task",
                ));
            }

            if normalized.is_none() && matches!(params.status, Some(TaskStatus::Recurring)) {
                return Err(TaskError::invalid_input(
                    "Recurring status requires a recurrence rule",
                ));
            }

            if let Some(rule) = normalized.as_deref() {
                if parse_recurrence_rule(rule).is_none() {
                    return Err(TaskError::invalid_input(format!(
                        "Unsupported recurrence rule: {rule}"
                    )));
                }
            }

            if normalized.is_some() {
                if !has_due_after_update {
                    return Err(TaskError::invalid_input(
                        "Recurring tasks require a due date",
                    ));
                }
            }

            task.set_value("recur", normalized.clone(), &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid recurrence: {e}")))?;
            if params.status.is_none() {
                let next_status = if normalized.is_some() {
                    TaskStatus::Recurring
                } else if matches!(task.get_status(), TcStatus::Recurring) {
                    TaskStatus::Pending
                } else {
                    TaskStatus::from(task.get_status())
                };
                task.set_status(next_status.into(), &mut ops).map_err(|e| {
                    TaskError::conflict(format!("Failed to update recurrence status: {e}"))
                })?;
            }
        } else if matches!(params.status, Some(TaskStatus::Recurring))
            && task.get_value("recur").is_none()
        {
            return Err(TaskError::invalid_input(
                "Recurring status requires a recurrence rule",
            ));
        }

        if original_had_recur && original_had_due && task.get_due().is_none() {
            return Err(TaskError::invalid_input(
                "You cannot remove the due date from a recurring task",
            ));
        }

        if original_status == TcStatus::Recurring && task.get_status() != TcStatus::Recurring {
            return Err(TaskError::invalid_input(
                "Use delete series or set a repeat-until date to stop a recurring series",
            ));
        }

        if let Some(until) = params.until {
            task.set_value("until", parse_date_opt_str_strict(&until)?, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid until date: {e}")))?;
        }
        for dependency in params.add_depends {
            let parsed = parse_uuid(&dependency)?;
            task.add_dependency(parsed, &mut ops).map_err(|e| {
                TaskError::invalid_input(format!("Failed to add dependency `{dependency}`: {e}"))
            })?;
        }
        for dependency in params.remove_depends {
            let parsed = parse_uuid(&dependency)?;
            task.remove_dependency(parsed, &mut ops).map_err(|e| {
                TaskError::invalid_input(format!("Failed to remove dependency `{dependency}`: {e}"))
            })?;
        }
        if let Some(start) = params.start {
            if start && !task.is_active() {
                task.start(&mut ops)
                    .map_err(|e| TaskError::conflict(format!("Failed to start task: {e}")))?;
            } else if !start && task.is_active() {
                task.stop(&mut ops)
                    .map_err(|e| TaskError::conflict(format!("Failed to stop task: {e}")))?;
            }
        }
        for uda in params.set_udas {
            if uda.value.is_empty() {
                task.remove_user_defined_attribute(uda.key, &mut ops)
                    .map_err(|e| TaskError::invalid_input(format!("Invalid UDA removal: {e}")))?;
            } else {
                task.set_user_defined_attribute(uda.key, uda.value, &mut ops)
                    .map_err(|e| TaskError::invalid_input(format!("Invalid UDA: {e}")))?;
            }
        }
        task.set_modified(Utc::now(), &mut ops)
            .map_err(|e| TaskError::storage(format!("Failed to set modified time: {e}")))?;
        replica
            .commit_operations(ops)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to update task: {e}")))?;

        let updated_status = task.get_status();

        if original_status == TcStatus::Recurring && updated_status != TcStatus::Recurring {
            cleanup_recurring_children(replica, uuid, true).await?;
        } else if original_status == TcStatus::Recurring || updated_status == TcStatus::Recurring {
            let changed = propagate_template_fields_to_children(replica, uuid).await?;
            if changed {
                debug!(
                    command = "update_task",
                    template = %uuid,
                    "propagated template changes to recurring children"
                );
            }
        }

        Self::apply_maintenance(replica, recurrence_limit).await?;
        Ok(())
    }

    pub async fn delete_tasks(&mut self, uuid_strs: Vec<String>) -> Result<()> {
        self.set_status_for_tasks(uuid_strs, Some(TcStatus::Deleted), false)
            .await
    }

    pub async fn delete_task_single(&mut self, uuid_str: String) -> Result<()> {
        self.set_status_for_tasks(vec![uuid_str], Some(TcStatus::Deleted), false)
            .await
    }

    pub async fn delete_task_series(&mut self, uuid_str: String) -> Result<()> {
        let template_uuid = parse_uuid(&uuid_str)?;
        let replica = self.replica_mut()?;

        let template = match replica.get_task(template_uuid).await {
            Ok(Some(t)) => t,
            Ok(None) => {
                return Err(TaskError::not_found(format!(
                    "Task `{}` not found",
                    uuid_str
                )));
            }
            Err(e) => return Err(TaskError::storage(format!("Failed to fetch task: {}", e))),
        };

        let is_template = template.get_status() == TcStatus::Recurring;
        let series_uuid = if is_template {
            template_uuid.to_string()
        } else {
            template
                .get_value("parent")
                .map(|s| s.to_string())
                .ok_or_else(|| {
                    TaskError::invalid_input(format!(
                        "Task `{}` is not part of a recurring series",
                        uuid_str
                    ))
                })?
        };

        let all_tasks = replica
            .all_tasks()
            .await
            .map_err(|e| TaskError::storage(format!("Failed to fetch tasks: {}", e)))?;

        let mut uuids_to_delete = vec![series_uuid.clone()];

        let child_uuids: Vec<String> = all_tasks
            .iter()
            .filter_map(|(_, task)| {
                let parent = task.get_value("parent").map(|s| s.to_string());
                if parent.as_deref() == Some(series_uuid.as_str()) {
                    Some(task.get_uuid().to_string())
                } else {
                    None
                }
            })
            .collect();

        uuids_to_delete.extend(child_uuids);

        if !uuids_to_delete.is_empty() {
            self.set_status_for_tasks(uuids_to_delete, Some(TcStatus::Deleted), false)
                .await?;
        }

        Ok(())
    }

    pub async fn complete_tasks(&mut self, uuid_strs: Vec<String>) -> Result<()> {
        self.set_status_for_tasks(uuid_strs, None, true).await
    }

    pub async fn done_task_single(&mut self, uuid_str: String) -> Result<()> {
        self.set_status_for_tasks(vec![uuid_str], None, true).await
    }

    pub fn done_task_series(&mut self, uuid_str: String) -> Result<()> {
        let _ = parse_uuid(&uuid_str)?;
        Err(TaskError::invalid_input(
            "Recurring series cannot be completed as a group; complete individual instances, delete the series, or set a repeat-until date",
        ))
    }

    pub async fn start_tasks(&mut self, uuid_strs: Vec<String>) -> Result<()> {
        self.set_active_for_tasks(uuid_strs, true).await
    }

    pub async fn stop_tasks(&mut self, uuid_strs: Vec<String>) -> Result<()> {
        self.set_active_for_tasks(uuid_strs, false).await
    }

    /// Syncs the replica with a TaskChampion sync server, then runs
    /// maintenance.
    ///
    /// Must run inside a Tokio runtime (TaskChampion's HTTP client needs one).
    /// Unlike the other methods, the returned future is not `Send`, because
    /// TaskChampion's `Server` trait is not; on a multi-threaded runtime, drive
    /// it on one thread, e.g. with `Handle::block_on` inside `spawn_blocking`.
    pub async fn sync(
        &mut self,
        url: String,
        client_id: String,
        encryption_secret: String,
    ) -> Result<()> {
        let config = ServerConfig::Remote {
            url,
            client_id: parse_uuid(&client_id)?,
            encryption_secret: encryption_secret.into_bytes(),
        };
        let mut server = config
            .into_server()
            .await
            .map_err(|e| TaskError::sync(format!("Failed to create server config: {e}")))?;
        self.sync_with(&mut server).await
    }

    async fn sync_with(&mut self, server: &mut Box<dyn Server>) -> Result<()> {
        let started_at = std::time::Instant::now();
        let recurrence_limit = self.recurrence_limit();
        let replica = self.replica_mut()?;
        replica
            .sync(server, false)
            .await
            .map_err(|e| TaskError::sync(format!("Sync failed: {}", error_chain(&e))))?;
        replica
            .rebuild_working_set(true)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to rebuild working set: {e}")))?;
        // TaskChampion keeps the dependency map it had before the sync, which
        // would leave blocked and blocking tasks, and their urgency, stale.
        replica
            .dependency_map(true)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to read dependencies: {e}")))?;
        Self::apply_maintenance(replica, recurrence_limit).await?;
        info!(
            command = "sync",
            elapsed_ms = started_at.elapsed().as_millis(),
            "completed sync"
        );
        Ok(())
    }

    pub async fn export_tasks(&mut self, include_deleted: bool) -> Result<String> {
        let mut all_tasks = self.load_maintained_tasks().await?;
        let now = Utc::now();
        let urgencies: Vec<_> = all_tasks
            .iter()
            .filter(|(_, task)| include_deleted || task.get_status() != TcStatus::Deleted)
            .map(|(uuid, task)| {
                let urgency =
                    calculate_urgency_with_inheritance(task, now, &self.config, &all_tasks);
                (*uuid, urgency)
            })
            .collect();
        let tasks = urgencies
            .into_iter()
            .filter_map(|(uuid, urgency)| Some((all_tasks.remove(&uuid)?, urgency)))
            .collect::<Vec<_>>();
        tw_json::tasks_to_json(tasks, &self.config)
    }

    pub async fn import_tasks(&mut self, json_data: String) -> Result<usize> {
        // Taskwarrior JSON is flat; Taskdroid's own backups wrap task data in
        // a "core" object. `parse_import` reports which one it saw.
        let cores = match tw_json::parse_import(&json_data)? {
            Some(cores) => cores,
            None => serde_json::from_str::<Vec<TaskSnapshot>>(&json_data)
                .map_err(|e| TaskError::invalid_input(format!("Invalid import payload: {e}")))?
                .into_iter()
                .map(|snapshot| snapshot.core)
                .collect(),
        };
        let count = cores.len();
        let recurrence_limit = self.recurrence_limit();
        let replica = self.replica_mut()?;
        let mut ops = Operations::new();
        ops.push(Operation::UndoPoint);

        for core in cores {
            let uuid = match Uuid::from_str(&core.uuid) {
                Ok(parsed) => parsed,
                Err(_) => Uuid::new_v4(),
            };
            let mut task =
                match replica.get_task(uuid).await.map_err(|e| {
                    TaskError::storage(format!("Failed to fetch task for import: {e}"))
                })? {
                    Some(task) => task,
                    None => replica.create_task(uuid, &mut ops).await.map_err(|e| {
                        TaskError::storage(format!("Failed to create imported task: {e}"))
                    })?,
                };

            let project = core.project.filter(|value| !value.is_empty());
            let priority = core.priority.filter(|value| !value.is_empty());
            let due = parse_optional_datetime(core.due.as_deref(), "due", &core.uuid)?;
            let wait = parse_optional_datetime(core.wait.as_deref(), "wait", &core.uuid)?;
            let scheduled =
                parse_optional_datetime_string(core.scheduled.as_deref(), "scheduled", &core.uuid)?;
            // `start` and `end` are TaskChampion timestamp properties, so they
            // must be stored as epoch seconds rather than formatted dates.
            let start = parse_optional_datetime(core.start.as_deref(), "start", &core.uuid)?
                .map(|dt| dt.timestamp().to_string());
            let end = parse_optional_datetime(core.end.as_deref(), "end", &core.uuid)?
                .map(|dt| dt.timestamp().to_string());
            let until = parse_optional_datetime_string(core.until.as_deref(), "until", &core.uuid)?;

            task.set_description(core.description, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid description: {e}")))?;
            task.set_status(core.status.into(), &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid status: {e}")))?;
            if !core.entry.trim().is_empty() {
                let entry = parse_iso8601(&core.entry).map_err(|e| {
                    TaskError::invalid_input(format!(
                        "Invalid entry date for task `{}`: {e}",
                        core.uuid
                    ))
                })?;
                task.set_entry(Some(entry), &mut ops)
                    .map_err(|e| TaskError::storage(format!("Failed to set entry: {e}")))?;
            } else if task.get_entry().is_none() {
                // Taskwarrior gives imported tasks without an entry timestamp
                // the current time, like `task add` does.
                task.set_entry(Some(Utc::now()), &mut ops)
                    .map_err(|e| TaskError::storage(format!("Failed to set entry: {e}")))?;
            }

            // Taskwarrior's import replaces the stored task with the imported
            // one: properties absent from the payload are cleared rather than
            // kept. TaskChampion stores project, recur, scheduled, until, and
            // other Taskwarrior properties as user-defined attributes, so
            // remove the old ones the payload does not set.
            let mut imported_properties: HashSet<String> =
                core.udas.iter().map(|uda| uda.key.clone()).collect();
            for (key, imported) in [
                ("project", project.is_some()),
                ("scheduled", scheduled.is_some()),
                ("until", until.is_some()),
                ("recur", core.recurrence.is_some()),
                // Taskdroid backups store the recurring-series linkage in
                // separate fields instead of `parent`/`imask` UDAs.
                ("parent", core.parent_uuid.is_some()),
                ("imask", core.recurrence_index.is_some()),
            ] {
                if imported {
                    imported_properties.insert(key.to_string());
                }
            }
            let existing_properties: Vec<String> = task
                .get_user_defined_attributes()
                .map(|(key, _)| key.to_string())
                .collect();
            for key in existing_properties {
                if !imported_properties.contains(&key) {
                    task.remove_user_defined_attribute(key, &mut ops)
                        .map_err(|e| {
                            TaskError::storage(format!("Failed to clear imported property: {e}"))
                        })?;
                }
            }

            task.set_due(due, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid due date: {e}")))?;
            task.set_wait(wait, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid wait date: {e}")))?;
            task.set_value("scheduled", scheduled, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid scheduled date: {e}")))?;
            task.set_value("sched", None::<String>, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid scheduled date: {e}")))?;
            task.set_value("start", start, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid start date: {e}")))?;
            // Taskwarrior preserves an existing `end` when it is omitted from
            // an import that leaves the task completed or deleted, because
            // those statuses generate an end date. It is cleared otherwise.
            if end.is_some() {
                task.set_value("end", end, &mut ops)
                    .map_err(|e| TaskError::invalid_input(format!("Invalid end date: {e}")))?;
            } else if matches!(core.status, TaskStatus::Completed | TaskStatus::Deleted) {
                if task.get_value("end").is_none() {
                    task.set_value("end", Some(Utc::now().timestamp().to_string()), &mut ops)
                        .map_err(|e| TaskError::invalid_input(format!("Invalid end date: {e}")))?;
                }
            } else {
                task.set_value("end", None::<String>, &mut ops)
                    .map_err(|e| TaskError::invalid_input(format!("Invalid end date: {e}")))?;
            }
            task.set_value("until", until, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid until date: {e}")))?;
            task.set_value("recur", core.recurrence, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid recurrence: {e}")))?;

            task.set_value("project", project, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid project: {e}")))?;
            task.set_value("priority", priority, &mut ops)
                .map_err(|e| TaskError::invalid_input(format!("Invalid priority: {e}")))?;

            // Tags, dependencies, and annotations are replaced, not merged.
            let existing_tags: Vec<Tag> = task.get_tags().filter(Tag::is_user).collect();
            for tag in existing_tags {
                task.remove_tag(&tag, &mut ops).map_err(|e| {
                    TaskError::storage(format!("Failed to clear imported tag: {e}"))
                })?;
            }
            for tag in core.tags {
                match Tag::from_str(&tag) {
                    Ok(parsed) => {
                        if let Err(error) = task.add_tag(&parsed, &mut ops) {
                            warn!(command = "import_tasks", tag = %tag, error = %error, "failed to add tag");
                        }
                    }
                    Err(error) => {
                        warn!(command = "import_tasks", tag = %tag, error = %error, "ignored invalid tag");
                    }
                }
            }

            let existing_dependencies: Vec<Uuid> = task.get_dependencies().collect();
            for dependency in existing_dependencies {
                task.remove_dependency(dependency, &mut ops).map_err(|e| {
                    TaskError::storage(format!("Failed to clear imported dependency: {e}"))
                })?;
            }
            for dependency in core.depends {
                match Uuid::from_str(&dependency) {
                    Ok(parsed) => {
                        if let Err(error) = task.add_dependency(parsed, &mut ops) {
                            warn!(command = "import_tasks", dependency = %dependency, error = %error, "failed to add dependency");
                        }
                    }
                    Err(error) => {
                        warn!(command = "import_tasks", dependency = %dependency, error = %error, "ignored invalid dependency");
                    }
                }
            }

            let existing_annotations: Vec<_> = task
                .get_annotations()
                .map(|annotation| annotation.entry)
                .collect();
            for entry in existing_annotations {
                task.remove_annotation(entry, &mut ops).map_err(|e| {
                    TaskError::storage(format!("Failed to clear imported annotation: {e}"))
                })?;
            }
            for annotation in core.annotations {
                if let Ok(entry) = parse_iso8601(&annotation.entry) {
                    task.add_annotation(
                        Annotation {
                            entry,
                            description: annotation.description,
                        },
                        &mut ops,
                    )
                    .map_err(|e| {
                        TaskError::invalid_input(format!("Failed to add annotation: {e}"))
                    })?;
                } else {
                    warn!(command = "import_tasks", entry = %annotation.entry, "ignored invalid annotation entry");
                }
            }

            for uda in core.udas {
                task.set_user_defined_attribute(uda.key, uda.value, &mut ops)
                    .map_err(|e| TaskError::invalid_input(format!("Invalid UDA: {e}")))?;
            }
            if let Some(parent) = core.parent_uuid {
                task.set_value("parent", Some(parent), &mut ops)
                    .map_err(|e| TaskError::invalid_input(format!("Invalid parent: {e}")))?;
            }
            if let Some(index) = core.recurrence_index {
                task.set_value("imask", Some(index.to_string()), &mut ops)
                    .map_err(|e| TaskError::invalid_input(format!("Invalid imask: {e}")))?;
            }
        }

        replica
            .commit_operations(ops)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to import tasks: {e}")))?;
        Self::apply_maintenance(replica, recurrence_limit).await?;
        Ok(count)
    }

    pub async fn apply_maintenance(replica: &mut Replica, recurrence_limit: usize) -> Result<()> {
        maintain_and_load(replica, recurrence_limit).await?;
        Ok(())
    }

    /// Deletes the tasks whose `until` date has passed. Returns whether any
    /// were, which makes `all_tasks` out of date.
    async fn expire_until_tasks(replica: &mut Replica, all_tasks: &TaskMap) -> Result<bool> {
        let now = Utc::now();
        let mut ops = Operations::new();
        let mut changed = false;
        for task in all_tasks.values() {
            if task.get_status() == TcStatus::Deleted {
                continue;
            }
            let Some(until_raw) = task.get_value("until") else {
                continue;
            };
            let Ok(until) = parse_iso8601(until_raw) else {
                continue;
            };
            if until <= now {
                let mut task = task.clone();
                task.set_status(TcStatus::Deleted, &mut ops).map_err(|e| {
                    TaskError::conflict(format!("Failed to expire task `{}`: {e}", task.get_uuid()))
                })?;
                task.set_modified(now, &mut ops).map_err(|e| {
                    TaskError::storage(format!("Failed to set modified for expired task: {e}"))
                })?;
                changed = true;
            }
        }

        if changed {
            replica
                .commit_operations(ops)
                .await
                .map_err(|e| TaskError::storage(format!("Failed to expire tasks: {e}")))?;
        }
        Ok(changed)
    }

    pub async fn ensure_recurrence_instances(
        replica: &mut Replica,
        recurrence_limit: usize,
    ) -> Result<()> {
        let all_tasks = load_all_tasks(replica).await?;
        Self::create_recurrence_instances(replica, &all_tasks, recurrence_limit).await?;
        Ok(())
    }

    /// Returns whether anything was written, which makes `all_tasks` out of
    /// date.
    async fn create_recurrence_instances(
        replica: &mut Replica,
        all_tasks: &TaskMap,
        recurrence_limit: usize,
    ) -> Result<bool> {
        let templates: Vec<_> = all_tasks
            .iter()
            .filter_map(|(_, task)| {
                if task.get_status() == TcStatus::Recurring {
                    Some(task.clone())
                } else {
                    None
                }
            })
            .collect();

        if templates.is_empty() {
            return Ok(false);
        }

        let now = Utc::now();
        let mut ops = Operations::new();
        let mut changed = false;

        for mut template in templates {
            let Some(recur) = template.get_value("recur") else {
                continue;
            };
            let Some(template_due) = template.get_due() else {
                continue;
            };
            let recurrence = match parse_recurrence_rule(recur) {
                Some(rule) => rule,
                None => continue,
            };
            let template_uuid = template.get_uuid().to_string();
            let until = template
                .get_value("until")
                .and_then(|value| parse_iso8601(value).ok());
            let series_expired = until.map(|limit| limit <= now).unwrap_or(false);

            let mut indexed_children: Vec<(usize, taskchampion::Task)> = all_tasks
                .iter()
                .filter_map(|(_, task)| {
                    if task.get_value("parent") != Some(template_uuid.as_str()) {
                        return None;
                    }
                    let index = task
                        .get_value("imask")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(0);
                    Some((index, task.clone()))
                })
                .collect();

            indexed_children.sort_by_key(|(index, _)| *index);

            while !series_expired
                && indexed_children
                    .iter()
                    .filter(|(_, child)| child.get_status() == TcStatus::Pending)
                    .count()
                    < recurrence_limit
            {
                let next_index = indexed_children
                    .iter()
                    .map(|(index, _)| *index)
                    .max()
                    .map(|max| max + 1)
                    .unwrap_or(0);

                if let Some(due) = due_for_index(template_due, recurrence, next_index) {
                    if until.map(|limit| due > limit).unwrap_or(false) {
                        break;
                    } else {
                        let child_uuid = Uuid::new_v4();
                        let mut child = replica.create_task(child_uuid, &mut ops).await.map_err(
                            |e| {
                                TaskError::storage(format!(
                                    "Failed to create recurring instance for `{template_uuid}`: {e}"
                                ))
                            },
                        )?;

                        child
                            .set_description(template.get_description().to_string(), &mut ops)
                            .map_err(|e| {
                                TaskError::invalid_input(format!(
                                    "Invalid recurring instance description: {e}"
                                ))
                            })?;
                        child.set_status(TcStatus::Pending, &mut ops).map_err(|e| {
                            TaskError::invalid_input(format!(
                                "Invalid recurring instance status: {e}"
                            ))
                        })?;
                        child.set_entry(Some(now), &mut ops).map_err(|e| {
                            TaskError::storage(format!(
                                "Failed to set recurring instance entry: {e}"
                            ))
                        })?;
                        child.set_due(Some(due), &mut ops).map_err(|e| {
                            TaskError::invalid_input(format!("Invalid recurring due date: {e}"))
                        })?;
                        if let Some(wait) = template
                            .get_wait()
                            .and_then(|wait| shift_date_by_due_offset(template_due, wait, due))
                        {
                            child.set_wait(Some(wait), &mut ops).map_err(|e| {
                                TaskError::invalid_input(format!(
                                    "Failed to propagate wait to recurring child: {e}"
                                ))
                            })?;
                        }
                        if let Some(sched) = template
                            .get_value("scheduled")
                            .or_else(|| template.get_value("sched"))
                        {
                            child
                                .set_value("scheduled", Some(sched.to_string()), &mut ops)
                                .map_err(|e| {
                                    TaskError::invalid_input(format!(
                                        "Failed to propagate scheduled date to recurring child: {e}"
                                    ))
                                })?;
                        }
                        child
                            .set_value("recur", Some(recur.to_string()), &mut ops)
                            .map_err(|e| {
                                TaskError::invalid_input(format!("Invalid recurrence: {e}"))
                            })?;
                        child
                            .set_value("parent", Some(template_uuid.clone()), &mut ops)
                            .map_err(|e| {
                                TaskError::invalid_input(format!(
                                    "Invalid recurring parent link: {e}"
                                ))
                            })?;
                        child
                            .set_value("imask", Some(next_index.to_string()), &mut ops)
                            .map_err(|e| {
                                TaskError::invalid_input(format!(
                                    "Invalid recurring mask index: {e}"
                                ))
                            })?;
                        if let Some(until_value) = template.get_value("until") {
                            child
                                .set_value("until", Some(until_value.to_string()), &mut ops)
                                .map_err(|e| {
                                    TaskError::invalid_input(format!(
                                        "Invalid recurring until date: {e}"
                                    ))
                                })?;
                        }
                        if let Some(project) = template.get_value("project") {
                            child
                                .set_value("project", Some(project.to_string()), &mut ops)
                                .map_err(|e| {
                                    TaskError::invalid_input(format!(
                                        "Invalid recurring project: {e}"
                                    ))
                                })?;
                        }

                        let priority = template.get_priority();
                        if !priority.is_empty() {
                            child
                                .set_priority(priority.to_string(), &mut ops)
                                .map_err(|e| {
                                    TaskError::invalid_input(format!(
                                        "Invalid recurring priority: {e}"
                                    ))
                                })?;
                        }

                        for tag in template.get_tags() {
                            if let Err(error) = child.add_tag(&tag, &mut ops) {
                                warn!(
                                    command = "ensure_recurrence_instances",
                                    tag = %tag,
                                    error = %error,
                                    "failed to copy recurring tag"
                                );
                            }
                        }
                        indexed_children.push((next_index, child));
                        indexed_children.sort_by_key(|(index, _)| *index);
                        changed = true;
                    }
                } else {
                    break;
                }
            }

            let mask = indexed_children
                .iter()
                .map(|(_, child)| recurrence_mask_char(child))
                .collect::<String>();
            let existing_mask = template.get_value("mask").map(str::to_string);
            let next_mask = if mask.is_empty() {
                None
            } else {
                Some(mask.clone())
            };
            if existing_mask != next_mask {
                template
                    .set_value("mask", next_mask, &mut ops)
                    .map_err(|e| {
                        TaskError::invalid_input(format!("Invalid recurrence mask: {e}"))
                    })?;
                changed = true;
            }

            // Reap exhausted template: if `until` has passed and no pending or
            // waiting children remain, delete the template (matching Taskwarrior).
            if series_expired && !mask.contains('-') && !mask.contains('W') {
                let uuid = template.get_uuid();
                template
                    .set_status(TcStatus::Deleted, &mut ops)
                    .map_err(|e| {
                        TaskError::conflict(format!(
                            "Failed to reap exhausted series `{uuid}`: {e}"
                        ))
                    })?;
                template.set_modified(now, &mut ops).map_err(|e| {
                    TaskError::storage(format!("Failed to set modified for reaped series: {e}"))
                })?;
                changed = true;
            }
        }

        if changed {
            replica
                .commit_operations(ops)
                .await
                .map_err(|e| TaskError::storage(format!("Failed to maintain recurrence: {e}")))?;
        }

        Ok(changed)
    }

    pub async fn set_status_for_tasks(
        &mut self,
        uuid_strs: Vec<String>,
        status: Option<TcStatus>,
        complete: bool,
    ) -> Result<()> {
        let recurrence_limit = self.recurrence_limit();
        let replica = self.replica_mut()?;
        let mut ops = Operations::new();
        ops.push(Operation::UndoPoint);
        for uuid_str in &uuid_strs {
            match Uuid::from_str(uuid_str) {
                Ok(uuid) => {
                    if let Some(mut task) = replica
                        .get_task(uuid)
                        .await
                        .map_err(|e| TaskError::storage(format!("Failed to fetch task: {e}")))?
                    {
                        if complete {
                            if task.get_status() == TcStatus::Recurring {
                                return Err(TaskError::invalid_input(format!(
                                    "Task `{uuid_str}` is a recurring template and cannot be completed; use delete series or set a repeat-until date"
                                )));
                            }
                            task.done(&mut ops).map_err(|e| {
                                TaskError::conflict(format!(
                                    "Failed to complete task `{uuid_str}`: {e}"
                                ))
                            })?;
                        } else if let Some(status) = status.as_ref() {
                            task.set_status(status.clone(), &mut ops).map_err(|e| {
                                TaskError::conflict(format!(
                                    "Failed to update task `{uuid_str}`: {e}"
                                ))
                            })?;
                        }
                        task.set_modified(Utc::now(), &mut ops).map_err(|e| {
                            TaskError::storage(format!("Failed to set modified time: {e}"))
                        })?;
                    }
                }
                Err(_) => {
                    warn!(command = "set_status_for_tasks", uuid = %uuid_str, "ignored invalid UUID")
                }
            }
        }
        replica
            .commit_operations(ops)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to commit task updates: {e}")))?;
        Self::apply_maintenance(replica, recurrence_limit).await?;
        Ok(())
    }

    pub async fn set_active_for_tasks(
        &mut self,
        uuid_strs: Vec<String>,
        active: bool,
    ) -> Result<()> {
        let recurrence_limit = self.recurrence_limit();
        let replica = self.replica_mut()?;
        let mut ops = Operations::new();
        ops.push(Operation::UndoPoint);
        for uuid_str in &uuid_strs {
            match Uuid::from_str(uuid_str) {
                Ok(uuid) => {
                    if let Some(mut task) = replica
                        .get_task(uuid)
                        .await
                        .map_err(|e| TaskError::storage(format!("Failed to fetch task: {e}")))?
                    {
                        if active && !task.is_active() {
                            task.start(&mut ops).map_err(|e| {
                                TaskError::conflict(format!(
                                    "Failed to start task `{uuid_str}`: {e}"
                                ))
                            })?;
                        } else if !active && task.is_active() {
                            task.stop(&mut ops).map_err(|e| {
                                TaskError::conflict(format!(
                                    "Failed to stop task `{uuid_str}`: {e}"
                                ))
                            })?;
                        }
                        task.set_modified(Utc::now(), &mut ops).map_err(|e| {
                            TaskError::storage(format!("Failed to set modified time: {e}"))
                        })?;
                    }
                }
                Err(_) => {
                    warn!(command = "set_active_for_tasks", uuid = %uuid_str, "ignored invalid UUID")
                }
            }
        }
        replica
            .commit_operations(ops)
            .await
            .map_err(|e| TaskError::storage(format!("Failed to commit task updates: {e}")))?;
        Self::apply_maintenance(replica, recurrence_limit).await?;
        Ok(())
    }

    // -- Config operations --

    pub fn get_all_config(&self) -> Vec<(String, String)> {
        self.config
            .all()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    pub fn get_config_value(&self, key: String) -> Option<String> {
        self.config.get(&key).map(|s| s.to_string())
    }

    pub fn set_config_value(&mut self, key: String, value: String) -> Result<()> {
        self.config.set(&key, &value);
        if self.config.has_file() {
            self.config.save()?;
        }
        Ok(())
    }
}

fn error_chain(error: &dyn StdError) -> String {
    let mut messages = vec![error.to_string()];
    let mut current = error.source();
    while let Some(source) = current {
        let message = source.to_string();
        if messages.last().is_none_or(|last| last != &message) {
            messages.push(message);
        }
        current = source.source();
    }
    messages.join(": ")
}

fn explicit_tag_names(task: &taskchampion::Task) -> HashSet<String> {
    task.get_tags()
        .map(|tag| tag.to_string())
        .filter(|tag| !is_virtual_tag_name(tag))
        .collect()
}

async fn propagate_template_fields_to_children(
    replica: &mut Replica,
    template_uuid: Uuid,
) -> Result<bool> {
    let template = replica
        .get_task(template_uuid)
        .await
        .map_err(|e| TaskError::storage(format!("Failed to fetch recurring template: {e}")))?
        .ok_or_else(|| {
            TaskError::not_found(format!(
                "Recurring template `{template_uuid}` no longer exists"
            ))
        })?;

    if template.get_status() != TcStatus::Recurring {
        return Ok(false);
    }

    let template_uuid_str = template_uuid.to_string();
    let template_description = template.get_description().to_string();
    let template_project = template.get_value("project").map(str::to_string);
    let template_priority = template.get_priority().to_string();
    let template_recur = template.get_value("recur").map(str::to_string);
    let template_until = template.get_value("until").map(str::to_string);
    let template_sched = template
        .get_value("scheduled")
        .or_else(|| template.get_value("sched"))
        .map(str::to_string);
    let template_wait = template.get_wait();
    let template_tags = explicit_tag_names(&template);

    let all_tasks = replica
        .all_tasks()
        .await
        .map_err(|e| TaskError::storage(format!("Failed to fetch tasks: {e}")))?;

    let mut ops = Operations::new();
    let mut changed = false;

    for (_, mut child) in all_tasks {
        if child.get_value("parent") != Some(template_uuid_str.as_str()) {
            continue;
        }
        if child.get_status() != TcStatus::Pending {
            continue;
        }

        if child.get_description() != template_description {
            child
                .set_description(template_description.clone(), &mut ops)
                .map_err(|e| {
                    TaskError::conflict(format!(
                        "Failed to propagate description to child `{}`: {e}",
                        child.get_uuid()
                    ))
                })?;
            changed = true;
        }

        if child.get_value("project") != template_project.as_deref() {
            child
                .set_value("project", template_project.clone(), &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to propagate project: {e}")))?;
            changed = true;
        }

        if child.get_priority() != template_priority {
            child
                .set_priority(template_priority.clone(), &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to propagate priority: {e}")))?;
            changed = true;
        }

        if child.get_value("recur") != template_recur.as_deref() {
            child
                .set_value("recur", template_recur.clone(), &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to propagate recurrence: {e}")))?;
            changed = true;
        }

        if child.get_value("until") != template_until.as_deref() {
            child
                .set_value("until", template_until.clone(), &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to propagate until: {e}")))?;
            changed = true;
        }

        let child_sched = child
            .get_value("scheduled")
            .or_else(|| child.get_value("sched"));
        if child_sched != template_sched.as_deref() {
            child
                .set_value("scheduled", template_sched.clone(), &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to propagate scheduled: {e}")))?;
            child
                .set_value("sched", None::<String>, &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to propagate scheduled: {e}")))?;
            changed = true;
        }

        let child_wait = match (template_wait, template.get_due(), child.get_due()) {
            (Some(wait), Some(template_due), Some(child_due)) => {
                shift_date_by_due_offset(template_due, wait, child_due)
            }
            _ => template_wait,
        };

        if child.get_wait() != child_wait {
            child
                .set_wait(child_wait, &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to propagate wait: {e}")))?;
            changed = true;
        }

        let child_tags = explicit_tag_names(&child);
        for stale in child_tags.difference(&template_tags) {
            if let Ok(tag) = Tag::from_str(stale) {
                child.remove_tag(&tag, &mut ops).map_err(|e| {
                    TaskError::conflict(format!("Failed to remove stale child tag `{stale}`: {e}"))
                })?;
                changed = true;
            }
        }
        for missing in template_tags.difference(&child_tags) {
            if let Ok(tag) = Tag::from_str(missing) {
                child.add_tag(&tag, &mut ops).map_err(|e| {
                    TaskError::conflict(format!("Failed to add missing child tag `{missing}`: {e}"))
                })?;
                changed = true;
            }
        }
    }

    if changed {
        replica.commit_operations(ops).await.map_err(|e| {
            TaskError::storage(format!("Failed to propagate recurring updates: {e}"))
        })?;
    }

    Ok(changed)
}

async fn cleanup_recurring_children(
    replica: &mut Replica,
    template_uuid: Uuid,
    pending_only: bool,
) -> Result<bool> {
    let template_uuid_str = template_uuid.to_string();
    let all_tasks = replica
        .all_tasks()
        .await
        .map_err(|e| TaskError::storage(format!("Failed to fetch tasks: {e}")))?;

    let mut ops = Operations::new();
    let mut changed = false;

    for (_, mut task) in all_tasks {
        if task.get_value("parent") != Some(template_uuid_str.as_str()) {
            continue;
        }
        if pending_only && task.get_status() != TcStatus::Pending {
            continue;
        }

        if task.get_value("parent").is_some() {
            task.set_value("parent", None::<String>, &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to clear parent link: {e}")))?;
            changed = true;
        }
        if task.get_value("imask").is_some() {
            task.set_value("imask", None::<String>, &mut ops)
                .map_err(|e| TaskError::conflict(format!("Failed to clear mask index: {e}")))?;
            changed = true;
        }
        if task.get_value("recur").is_some() {
            task.set_value("recur", None::<String>, &mut ops)
                .map_err(|e| {
                    TaskError::conflict(format!("Failed to clear recurrence metadata: {e}"))
                })?;
            changed = true;
        }
    }

    if changed {
        replica.commit_operations(ops).await.map_err(|e| {
            TaskError::storage(format!("Failed to cleanup recurring children: {e}"))
        })?;
    }

    Ok(changed)
}

fn parse_optional_datetime(
    value: Option<&str>,
    field: &str,
    uuid: &str,
) -> Result<Option<DateTime<Utc>>> {
    match value {
        Some(raw) => parse_iso8601(raw).map(Some).map_err(|e| {
            TaskError::invalid_input(format!("Invalid {field} date for task `{uuid}`: {e}"))
        }),
        None => Ok(None),
    }
}

fn parse_optional_datetime_string(
    value: Option<&str>,
    field: &str,
    uuid: &str,
) -> Result<Option<String>> {
    parse_optional_datetime(value, field, uuid).map(|opt| opt.map(|dt| dt.to_rfc3339()))
}

async fn load_all_tasks(replica: &mut Replica) -> Result<TaskMap> {
    replica
        .all_tasks()
        .await
        .map_err(|e| TaskError::storage(format!("Failed to fetch tasks: {e}")))
}

/// Expires tasks and creates recurring instances, then returns every task.
///
/// Reading all tasks is the main cost of a query, so the steps share one read
/// and only a step that wrote something causes another.
async fn maintain_and_load(replica: &mut Replica, recurrence_limit: usize) -> Result<TaskMap> {
    let mut tasks = load_all_tasks(replica).await?;
    if TaskDb::expire_until_tasks(replica, &tasks).await? {
        tasks = load_all_tasks(replica).await?;
    }
    if TaskDb::create_recurrence_instances(replica, &tasks, recurrence_limit).await? {
        tasks = load_all_tasks(replica).await?;
    }
    Ok(tasks)
}

fn matches_filter(
    task: &taskchampion::Task,
    filter: &TaskFilter,
    search: Option<&CompiledQuery>,
    now: DateTime<Utc>,
    config: &Taskrc,
) -> bool {
    if let Some(status) = filter.status {
        if map_tc_to_status(task.get_status()) != status {
            return false;
        }
    }
    if let Some(project) = &filter.project {
        if task.get_value("project") != Some(project.as_str()) {
            return false;
        }
    }
    if search.is_some_and(|search| !search.matches(task, now, config)) {
        return false;
    }
    for tag in &filter.tags {
        if let Ok(parsed) = Tag::from_str(tag) {
            if !task.has_tag(&parsed) {
                return false;
            }
        }
    }
    true
}

fn queue_of(task: &taskchampion::Task, now: DateTime<Utc>) -> Option<TaskQueue> {
    if map_tc_to_status(task.get_status()) != TaskStatus::Pending {
        return None;
    }
    let scheduled = task
        .get_value("scheduled")
        .or_else(|| task.get_value("sched"))
        .and_then(parse_date_opt);
    Some(if is_waiting_at(task, now) {
        TaskQueue::Waiting
    } else if scheduled.is_some_and(|date| date > now) {
        TaskQueue::Scheduled
    } else {
        TaskQueue::Ready
    })
}

/// Cuts one page out of the sorted matches. A snapshot copies every field of
/// a task, so only the tasks on the page get one.
fn ranked_page(ranked: &[RankedTask], offset: usize, limit: usize) -> QueryResult {
    let total = ranked.len();
    let tasks: Vec<_> = ranked
        .iter()
        .skip(offset)
        .take(limit)
        .map(|ranked| task_snapshot_from_task_with_urgency(ranked.task, ranked.urgency))
        .collect();
    let end = offset + tasks.len();
    QueryResult {
        tasks,
        total,
        next_offset: (end < total).then_some(end),
    }
}

fn sort_ranked(tasks: &mut [RankedTask], field: SortField, descending: bool) {
    // Tasks without the date sort after those with it.
    fn by_date(a: Option<DateTime<Utc>>, b: Option<DateTime<Utc>>) -> Ordering {
        match (a, b) {
            (Some(a), Some(b)) => a.cmp(&b),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
    }

    tasks.sort_by(|a, b| {
        let ordering = match field {
            SortField::Urgency => a.urgency.partial_cmp(&b.urgency).unwrap_or(Ordering::Equal),
            SortField::Due => by_date(a.task.get_due(), b.task.get_due()),
            SortField::Created => by_date(a.task.get_entry(), b.task.get_entry()),
        };

        if descending {
            ordering.reverse()
        } else {
            ordering
        }
        .then_with(|| a.task.get_uuid().cmp(&b.task.get_uuid()))
    });
}

fn parse_uuid(value: &str) -> Result<Uuid> {
    Uuid::from_str(value)
        .map_err(|e| TaskError::invalid_input(format!("Invalid UUID `{value}`: {e}")))
}

pub fn normalize_recurrence(value: Option<String>) -> Option<String> {
    value.and_then(|entry| {
        let trimmed = entry.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

#[derive(Clone, Copy)]
pub enum RecurrenceRule {
    Seconds(i64),
    Days(i64),
    Months(i32),
    Weekdays,
}

pub fn parse_recurrence_rule(value: &str) -> Option<RecurrenceRule> {
    let normalized = value.trim().to_lowercase();
    match normalized.as_str() {
        "daily" => Some(RecurrenceRule::Days(1)),
        "weekly" => Some(RecurrenceRule::Days(7)),
        "biweekly" | "bi-weekly" => Some(RecurrenceRule::Days(14)),
        "monthly" => Some(RecurrenceRule::Months(1)),
        "bimonthly" => Some(RecurrenceRule::Months(2)),
        "quarterly" => Some(RecurrenceRule::Months(3)),
        "semiannual" | "semi-annually" | "semiannually" => Some(RecurrenceRule::Months(6)),
        "yearly" | "annual" | "annually" => Some(RecurrenceRule::Months(12)),
        "biannual" | "biyearly" => Some(RecurrenceRule::Months(24)),
        "weekdays" | "weekday" => Some(RecurrenceRule::Weekdays),
        _ => parse_period_recurrence(&normalized),
    }
}

pub fn due_for_index(
    base_due: DateTime<Utc>,
    recurrence: RecurrenceRule,
    index: usize,
) -> Option<DateTime<Utc>> {
    match recurrence {
        RecurrenceRule::Seconds(seconds) => {
            Some(base_due + Duration::seconds(seconds.checked_mul(index as i64)?))
        }
        RecurrenceRule::Days(days) => {
            Some(base_due + Duration::days(days.checked_mul(index as i64)?))
        }
        RecurrenceRule::Months(months) => add_months(base_due, months.checked_mul(index as i32)?),
        RecurrenceRule::Weekdays => {
            if index == 0 {
                return Some(base_due);
            }
            let mut current = base_due;
            let mut remaining = index;
            while remaining > 0 {
                current += Duration::days(1);
                match current.weekday() {
                    Weekday::Sat | Weekday::Sun => {}
                    _ => remaining -= 1,
                }
            }
            Some(current)
        }
    }
}

fn parse_period_recurrence(value: &str) -> Option<RecurrenceRule> {
    if value.len() < 2 {
        return None;
    }

    if let Some(time_period) = value.strip_prefix("pt") {
        return parse_time_period_recurrence(time_period);
    }

    let period = value.strip_prefix('p').unwrap_or(value);
    if let Some(amount) = period.strip_suffix("mo") {
        let amount = amount.parse::<i64>().ok()?;
        return positive_months(amount);
    }

    let (amount, unit) = period.split_at(period.len() - 1);
    let amount = amount.parse::<i64>().ok()?;
    if amount <= 0 {
        return None;
    }

    match unit {
        "d" => Some(RecurrenceRule::Days(amount)),
        "w" => Some(RecurrenceRule::Days(amount.checked_mul(7)?)),
        // Taskwarrior recurrence shorthand uses `m` for months here.
        "m" => positive_months(amount),
        "y" => amount
            .checked_mul(12)
            .and_then(|months| i32::try_from(months).ok())
            .map(RecurrenceRule::Months),
        "h" => amount.checked_mul(60 * 60).map(RecurrenceRule::Seconds),
        _ => None,
    }
}

fn parse_time_period_recurrence(value: &str) -> Option<RecurrenceRule> {
    if value.len() < 2 {
        return None;
    }

    let (amount, unit) = value.split_at(value.len() - 1);
    let amount = amount.parse::<i64>().ok()?;
    if amount <= 0 {
        return None;
    }

    let seconds = match unit {
        "h" => amount.checked_mul(60 * 60)?,
        "m" => amount.checked_mul(60)?,
        "s" => amount,
        _ => return None,
    };
    Some(RecurrenceRule::Seconds(seconds))
}

fn positive_months(amount: i64) -> Option<RecurrenceRule> {
    if amount <= 0 {
        None
    } else {
        i32::try_from(amount).ok().map(RecurrenceRule::Months)
    }
}

fn add_months(date: DateTime<Utc>, months: i32) -> Option<DateTime<Utc>> {
    if months == 0 {
        return Some(date);
    }

    let naive = date.naive_utc();
    let base_month = naive.month0() as i32;
    let total_months = base_month + months;
    let year = naive.year() + total_months.div_euclid(12);
    let month0 = total_months.rem_euclid(12) as u32;
    let month = month0 + 1;
    let day = naive.day();
    let max_day = days_in_month(year, month);
    let clamped_day = day.min(max_day);
    let date_part = NaiveDate::from_ymd_opt(year, month, clamped_day)?;
    let time_part = naive.time();
    let shifted = date_part.and_time(time_part);
    Some(DateTime::from_naive_utc_and_offset(shifted, Utc))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    let this_month = NaiveDate::from_ymd_opt(year, month, 1);
    match (this_month, next_month) {
        (Some(this), Some(next)) => (next - this).num_days() as u32,
        _ => 28,
    }
}

fn shift_date_by_due_offset(
    template_due: DateTime<Utc>,
    template_date: DateTime<Utc>,
    child_due: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    child_due.checked_add_signed(template_date - template_due)
}

fn recurrence_mask_char(task: &taskchampion::Task) -> char {
    match task.get_status() {
        TcStatus::Completed => '+',
        TcStatus::Deleted => 'X',
        _ => {
            if task.is_waiting() {
                'W'
            } else {
                '-'
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pending task called `description`, with `fields` set on it.
    async fn add_raw_task(replica: &mut Replica, description: &str, fields: &[(&str, &str)]) {
        let mut ops = Operations::new();
        let mut task = replica.create_task(Uuid::new_v4(), &mut ops).await.unwrap();
        task.set_description(description.into(), &mut ops).unwrap();
        task.set_status(TcStatus::Pending, &mut ops).unwrap();
        for (key, value) in fields {
            if *key == "status" && *value == "recurring" {
                task.set_status(TcStatus::Recurring, &mut ops).unwrap();
            } else {
                task.set_value(*key, Some(value.to_string()), &mut ops)
                    .unwrap();
            }
        }
        replica.commit_operations(ops).await.unwrap();
    }

    fn pending_filter() -> TaskFilter {
        TaskFilter {
            status: Some(TaskStatus::Pending),
            project: None,
            tags: Vec::new(),
            search_term: None,
        }
    }

    #[tokio::test]
    async fn synced_dependencies_block_at_once() {
        let server_dir = std::env::temp_dir().join(format!("tw-sync-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&server_dir).unwrap();
        let server = || async {
            ServerConfig::Local {
                server_dir: server_dir.clone(),
            }
            .into_server()
            .await
            .unwrap()
        };

        let mut replica = Replica::new(Storage::in_memory());
        add_raw_task(&mut replica, "first", &[]).await;
        let first = replica.all_task_uuids().await.unwrap()[0];
        add_raw_task(&mut replica, "second", &[(&format!("dep_{first}"), "")]).await;
        replica.sync(&mut server().await, false).await.unwrap();

        // Listing before the sync makes the replica cache its dependencies.
        let mut db = TaskDb::new();
        db.replica = Some(Replica::new(Storage::in_memory()));
        assert!(db.load_maintained_tasks().await.unwrap().is_empty());
        db.sync_with(&mut server().await).await.unwrap();

        let tasks = db.load_maintained_tasks().await.unwrap();
        assert_eq!(tasks.len(), 2);
        for (uuid, task) in &tasks {
            assert_eq!(task.is_blocking(), *uuid == first);
            assert_eq!(task.is_blocked(), *uuid != first);
        }
        std::fs::remove_dir_all(server_dir).unwrap();
    }

    #[tokio::test]
    async fn labels_are_distinct_and_skip_virtual_tags() {
        let mut replica = Replica::new(Storage::in_memory());
        add_raw_task(&mut replica, "a", &[("project", "work"), ("tag_home", "")]).await;
        add_raw_task(&mut replica, "b", &[("project", "work"), ("tag_next", "")]).await;
        add_raw_task(&mut replica, "c", &[("tag_home", ""), ("tag_READY", "")]).await;
        let mut db = TaskDb::new();
        db.replica = Some(replica);

        let labels = db.task_labels().await.unwrap();

        assert_eq!(labels.tags, ["home", "next"]);
        assert_eq!(labels.projects, ["work"]);
    }

    #[tokio::test]
    async fn undo_names_the_tasks_it_touched() {
        let mut replica = Replica::new(Storage::in_memory());
        for name in ["a", "b", "c"] {
            add_raw_task(&mut replica, name, &[]).await;
        }
        let uuids = replica.all_task_uuids().await.unwrap();
        let mut db = TaskDb::new();
        db.replica = Some(replica);
        let mut done: Vec<_> = uuids[..2].iter().map(Uuid::to_string).collect();
        done.sort();
        db.complete_tasks(done.clone()).await.unwrap();

        assert_eq!(db.undo().await.unwrap(), Some(done));
    }

    #[tokio::test]
    async fn undo_with_no_changes_is_none() {
        let mut db = TaskDb::new();
        db.replica = Some(Replica::new(Storage::in_memory()));

        assert_eq!(db.undo().await.unwrap(), None);
    }

    #[tokio::test]
    async fn get_tasks_leaves_out_unknown_uuids() {
        let mut replica = Replica::new(Storage::in_memory());
        add_raw_task(&mut replica, "a", &[]).await;
        let uuid = replica.all_task_uuids().await.unwrap()[0].to_string();
        let mut db = TaskDb::new();
        db.replica = Some(replica);

        let tasks = db
            .get_tasks(vec![
                Uuid::new_v4().to_string(),
                "nonsense".into(),
                uuid.clone(),
            ])
            .await
            .unwrap();

        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].core.uuid, uuid);
    }

    #[tokio::test]
    async fn queues_split_pending_tasks_and_count_them_all() {
        let mut replica = Replica::new(Storage::in_memory());
        let soon = (Utc::now() + Duration::days(2)).timestamp().to_string();
        let past = (Utc::now() - Duration::days(2)).timestamp().to_string();
        for name in ["r1", "r2", "r3"] {
            add_raw_task(&mut replica, name, &[("scheduled", &past)]).await;
        }
        add_raw_task(&mut replica, "s", &[("scheduled", &soon)]).await;
        // Waiting wins over scheduled.
        add_raw_task(&mut replica, "w", &[("wait", &soon), ("scheduled", &soon)]).await;
        let mut db = TaskDb::new();
        db.replica = Some(replica);

        let limits = QueueLimits {
            ready: 2,
            waiting: 2,
            scheduled: 2,
        };
        let pages = db.query_queues(pending_filter(), limits).await.unwrap();

        assert_eq!((pages.ready.tasks.len(), pages.ready.total), (2, 3));
        assert_eq!(pages.ready.next_offset, Some(2));
        assert_eq!(pages.waiting.tasks[0].core.description, "w");
        assert_eq!(pages.waiting.total, 1);
        assert_eq!(pages.scheduled.tasks[0].core.description, "s");
        assert_eq!(pages.scheduled.next_offset, None);

        // The next page picks up exactly where the first one ended.
        let query = Query::from_filter(pending_filter(), 2, 2);
        let next = db.query_queue(query, TaskQueue::Ready).await.unwrap();
        assert_eq!((next.tasks.len(), next.total), (1, 3));
        let mut names: Vec<_> = pages
            .ready
            .tasks
            .iter()
            .chain(&next.tasks)
            .map(|task| task.core.description.as_str())
            .collect();
        names.sort();
        assert_eq!(names, ["r1", "r2", "r3"]);
    }

    #[tokio::test]
    async fn a_query_sees_what_its_own_maintenance_wrote() {
        let mut replica = Replica::new(Storage::in_memory());
        let past = (Utc::now() - Duration::days(1)).timestamp().to_string();
        let due = (Utc::now() + Duration::days(1)).timestamp().to_string();
        add_raw_task(&mut replica, "expired", &[("until", &past)]).await;
        add_raw_task(
            &mut replica,
            "series",
            &[("status", "recurring"), ("recur", "daily"), ("due", &due)],
        )
        .await;
        let mut db = TaskDb::new();
        db.replica = Some(replica);

        let result = db
            .query_tasks(Query::from_filter(pending_filter(), 0, 10))
            .await
            .unwrap();

        // The expired task is gone and the series already has its instance.
        assert_eq!(result.total, 1);
        assert_eq!(result.tasks[0].core.description, "series");
        assert!(result.tasks[0].computed.is_recurring_instance);
    }

    #[tokio::test]
    async fn recurring_child_inherits_wait() {
        let mut replica = Replica::new(Storage::in_memory());
        let mut ops = Operations::new();

        let template_uuid = Uuid::new_v4();

        let mut template = replica.create_task(template_uuid, &mut ops).await.unwrap();
        template.set_status(TcStatus::Recurring, &mut ops).unwrap();
        template
            .set_value("recur", Some("daily".to_string()), &mut ops)
            .unwrap();
        template
            .set_due(
                Some(parse_iso8601("2026-04-01T00:00:00Z").unwrap()),
                &mut ops,
            )
            .unwrap();

        let wait = parse_iso8601("2026-04-05T00:00:00Z").unwrap();
        template.set_wait(Some(wait), &mut ops).unwrap();

        replica.commit_operations(ops).await.unwrap();

        TaskDb::ensure_recurrence_instances(&mut replica, 1)
            .await
            .unwrap();

        let template_uuid_text = template_uuid.to_string();
        let children: Vec<_> = replica
            .all_tasks()
            .await
            .unwrap()
            .into_iter()
            .filter(|(_, t)| t.get_value("parent") == Some(template_uuid_text.as_str()))
            .collect();

        assert!(!children.is_empty());
        let child = &children[0].1;

        assert_eq!(child.get_wait(), Some(wait));
    }

    #[tokio::test]
    async fn recurring_child_inherits_scheduled() {
        let mut replica = Replica::new(Storage::in_memory());
        let mut ops = Operations::new();

        let template_uuid = Uuid::new_v4();

        let mut template = replica.create_task(template_uuid, &mut ops).await.unwrap();
        template.set_status(TcStatus::Recurring, &mut ops).unwrap();
        template
            .set_value("recur", Some("daily".to_string()), &mut ops)
            .unwrap();
        template
            .set_due(
                Some(parse_iso8601("2026-04-01T00:00:00Z").unwrap()),
                &mut ops,
            )
            .unwrap();
        template
            .set_value(
                "scheduled",
                Some("2026-04-10T00:00:00Z".to_string()),
                &mut ops,
            )
            .unwrap();

        replica.commit_operations(ops).await.unwrap();

        TaskDb::ensure_recurrence_instances(&mut replica, 1)
            .await
            .unwrap();

        let template_uuid_text = template_uuid.to_string();
        let children: Vec<_> = replica
            .all_tasks()
            .await
            .unwrap()
            .into_iter()
            .filter(|(_, t)| t.get_value("parent") == Some(template_uuid_text.as_str()))
            .collect();

        assert!(!children.is_empty());
        let child = &children[0].1;

        assert_eq!(child.get_value("scheduled"), Some("2026-04-10T00:00:00Z"));
    }

    #[tokio::test]
    async fn recurring_demotion_cleans_pending_children_only() {
        let mut replica = Replica::new(Storage::in_memory());
        let mut ops = Operations::new();

        let template_uuid = Uuid::new_v4();

        let mut template = replica.create_task(template_uuid, &mut ops).await.unwrap();
        template.set_status(TcStatus::Recurring, &mut ops).unwrap();
        template
            .set_value("recur", Some("daily".to_string()), &mut ops)
            .unwrap();
        template
            .set_due(
                Some(parse_iso8601("2026-04-01T00:00:00Z").unwrap()),
                &mut ops,
            )
            .unwrap();

        let mut child = replica.create_task(Uuid::new_v4(), &mut ops).await.unwrap();
        child.set_status(TcStatus::Pending, &mut ops).unwrap();
        child
            .set_value("parent", Some(template_uuid.to_string()), &mut ops)
            .unwrap();

        replica.commit_operations(ops).await.unwrap();

        cleanup_recurring_children(&mut replica, template_uuid, true)
            .await
            .unwrap();

        let child = replica.get_task(child.get_uuid()).await.unwrap().unwrap();

        assert!(child.get_value("parent").is_none());
    }

    #[test]
    fn parses_supported_recurrence_rules() {
        assert!(matches!(
            parse_recurrence_rule("daily"),
            Some(RecurrenceRule::Days(1))
        ));
        assert!(matches!(
            parse_recurrence_rule("bi-weekly"),
            Some(RecurrenceRule::Days(14))
        ));
        assert!(matches!(
            parse_recurrence_rule("quarterly"),
            Some(RecurrenceRule::Months(3))
        ));
        assert!(matches!(
            parse_recurrence_rule("P6M"),
            Some(RecurrenceRule::Months(6))
        ));
        assert!(matches!(
            parse_recurrence_rule("2mo"),
            Some(RecurrenceRule::Months(2))
        ));
        assert!(matches!(
            parse_recurrence_rule("3w"),
            Some(RecurrenceRule::Days(21))
        ));
        assert!(matches!(
            parse_recurrence_rule("PT1H"),
            Some(RecurrenceRule::Seconds(3600))
        ));
        assert!(matches!(
            parse_recurrence_rule("weekdays"),
            Some(RecurrenceRule::Weekdays)
        ));
        assert!(parse_recurrence_rule("fortnightly").is_none());
    }

    #[test]
    fn monthly_recurrence_clamps_day_for_short_months() {
        let base = parse_iso8601("2026-01-31T00:00:00Z").expect("base date must parse");
        let next = due_for_index(base, RecurrenceRule::Months(1), 1).expect("next date");
        assert_eq!(next.to_rfc3339(), "2026-02-28T00:00:00+00:00");
    }

    #[tokio::test]
    async fn recurrence_limit_zero_stops_instance_generation() {
        let mut state = TaskDb {
            replica: Some(Replica::new(Storage::in_memory())),
            config: Taskrc::default(),
        };

        state
            .set_recurrence_limit(0)
            .await
            .expect("set recurrence limit to zero");

        let uuid = state
            .add_task(CreateTaskParams {
                description: "No instances".to_string(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                due: Some("2026-04-01T00:00:00Z".to_string()),
                wait: None,
                scheduled: None,
                recurrence: Some("daily".to_string()),
                until: None,
                udas: vec![],
            })
            .await
            .expect("add recurring task");

        let mut replica = state.replica.take().expect("replica available");
        let children = replica
            .all_tasks()
            .await
            .expect("load tasks")
            .into_iter()
            .filter(|(_, task)| task.get_value("parent") == Some(uuid.as_str()))
            .count();
        assert_eq!(children, 0);
    }

    #[test]
    fn recurrence_limit_negative_is_clamped_to_zero() {
        let mut state = TaskDb {
            replica: None,
            config: Taskrc::default(),
        };
        state.config.set("recurrence.limit", "-1");
        assert_eq!(state.recurrence_limit(), 0);
    }

    #[test]
    fn recurrence_limit_above_128_is_clamped() {
        let mut state = TaskDb {
            replica: None,
            config: Taskrc::default(),
        };
        state.config.set("recurrence.limit", "200");
        assert_eq!(state.recurrence_limit(), 128);
    }

    #[test]
    fn recurrence_limit_normal_value() {
        let mut state = TaskDb {
            replica: None,
            config: Taskrc::default(),
        };
        state.config.set("recurrence.limit", "5");
        assert_eq!(state.recurrence_limit(), 5);
    }

    #[tokio::test]
    async fn recurrence_limit_applies_to_synced_templates_without_uda() {
        let mut replica = Replica::new(Storage::in_memory());
        let mut ops = Operations::new();

        let template_uuid = Uuid::new_v4();
        let mut template = replica
            .create_task(template_uuid, &mut ops)
            .await
            .expect("create template");
        template
            .set_description("Synced template".to_string(), &mut ops)
            .expect("set description");
        template
            .set_status(TcStatus::Recurring, &mut ops)
            .expect("set recurring");
        template
            .set_due(
                Some(parse_iso8601("2026-01-01T00:00:00Z").expect("parse due")),
                &mut ops,
            )
            .expect("set due");
        template
            .set_value("recur", Some("daily".to_string()), &mut ops)
            .expect("set recur");
        replica.commit_operations(ops).await.expect("commit setup");

        let mut state = TaskDb {
            replica: Some(replica),
            config: Taskrc::default(),
        };
        state
            .set_recurrence_limit(2)
            .await
            .expect("set recurrence limit");

        let mut replica = state.replica.take().expect("replica available");
        let template_uuid_text = template_uuid.to_string();
        let children = replica
            .all_tasks()
            .await
            .expect("load tasks")
            .into_iter()
            .filter(|(_, task)| task.get_value("parent") == Some(template_uuid_text.as_str()))
            .count();
        assert_eq!(children, 2);
    }

    #[tokio::test]
    async fn template_update_propagates_description_to_pending_children() {
        let mut replica = Replica::new(Storage::in_memory());
        let mut ops = Operations::new();

        let template_uuid = Uuid::new_v4();
        let child_uuid = Uuid::new_v4();

        let mut template = replica
            .create_task(template_uuid, &mut ops)
            .await
            .expect("create template");
        template
            .set_description("Parent A".to_string(), &mut ops)
            .expect("set template description");
        template
            .set_status(TcStatus::Recurring, &mut ops)
            .expect("set template status");
        template
            .set_value("recur", Some("weekly".to_string()), &mut ops)
            .expect("set recur");
        template
            .set_due(
                Some(parse_iso8601("2026-04-01T00:00:00Z").expect("parse due")),
                &mut ops,
            )
            .expect("set due");

        let mut child = replica
            .create_task(child_uuid, &mut ops)
            .await
            .expect("create child");
        child
            .set_description("Parent A".to_string(), &mut ops)
            .expect("set child description");
        child
            .set_status(TcStatus::Pending, &mut ops)
            .expect("set child status");
        child
            .set_value("parent", Some(template_uuid.to_string()), &mut ops)
            .expect("set parent");
        child
            .set_value("imask", Some("0".to_string()), &mut ops)
            .expect("set imask");

        replica.commit_operations(ops).await.expect("commit setup");

        let mut ops = Operations::new();
        let mut template = replica
            .get_task(template_uuid)
            .await
            .expect("load template")
            .expect("template exists");
        template
            .set_description("Parent B".to_string(), &mut ops)
            .expect("update template description");
        replica
            .commit_operations(ops)
            .await
            .expect("commit template update");

        let changed = propagate_template_fields_to_children(&mut replica, template_uuid)
            .await
            .expect("propagation succeeds");
        assert!(changed);

        let child = replica
            .get_task(child_uuid)
            .await
            .expect("load child")
            .expect("child exists");
        assert_eq!(child.get_description(), "Parent B");
    }

    #[tokio::test]
    async fn demoted_recurring_template_clears_recur_and_mask() {
        let mut replica = Replica::new(Storage::in_memory());
        let mut ops = Operations::new();

        let template_uuid = Uuid::new_v4();
        let mut template = replica
            .create_task(template_uuid, &mut ops)
            .await
            .expect("create template");
        template
            .set_description("Template".to_string(), &mut ops)
            .expect("set description");
        template
            .set_status(TcStatus::Recurring, &mut ops)
            .expect("set status");
        template
            .set_value("recur", Some("weekly".to_string()), &mut ops)
            .expect("set recur");
        template
            .set_value("mask", Some("-".to_string()), &mut ops)
            .expect("set mask");

        replica.commit_operations(ops).await.expect("commit setup");

        let mut state = TaskDb {
            replica: Some(replica),
            config: Taskrc::default(),
        };
        let result = state
            .update_task(
                template_uuid.to_string(),
                UpdateTaskParams {
                    description: None,
                    status: Some(TaskStatus::Pending),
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
                },
            )
            .await;

        assert!(result.is_err());
        let mut replica = state.replica.take().expect("replica available");
        let updated = replica
            .get_task(template_uuid)
            .await
            .expect("load template")
            .expect("template exists");
        assert_eq!(updated.get_status(), TcStatus::Recurring);
        assert_eq!(updated.get_value("recur"), Some("weekly"));
        assert_eq!(updated.get_value("mask"), Some("-"));
    }

    #[tokio::test]
    async fn generated_recurring_children_shift_wait_relative_to_due() {
        let mut state = TaskDb {
            replica: Some(Replica::new(Storage::in_memory())),
            config: Taskrc::default(),
        };

        state
            .set_recurrence_limit(2)
            .await
            .expect("set recurrence limit");

        let uuid = state
            .add_task(CreateTaskParams {
                description: "Offset wait".to_string(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                due: Some("2026-01-10T09:00:00Z".to_string()),
                wait: Some("2026-01-09T09:00:00Z".to_string()),
                scheduled: None,
                recurrence: Some("daily".to_string()),
                until: None,
                udas: vec![],
            })
            .await
            .expect("add recurring task");

        let mut replica = state.replica.take().expect("replica available");
        let children = replica
            .all_tasks()
            .await
            .expect("load tasks")
            .into_iter()
            .filter_map(|(_, task)| {
                if task.get_value("parent") == Some(uuid.as_str()) {
                    Some(task)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();

        let second = children
            .iter()
            .find(|task| task.get_value("imask") == Some("1"))
            .expect("second child exists");
        assert_eq!(
            second.get_due().map(|date| date.to_rfc3339()),
            Some("2026-01-11T09:00:00+00:00".to_string())
        );
        assert_eq!(
            second.get_wait().map(|date| date.to_rfc3339()),
            Some("2026-01-10T09:00:00+00:00".to_string())
        );
    }

    #[tokio::test]
    async fn clearing_child_recurrence_is_rejected() {
        let mut state = TaskDb {
            replica: Some(Replica::new(Storage::in_memory())),
            config: Taskrc::default(),
        };

        let template_uuid = state
            .add_task(CreateTaskParams {
                description: "Series".to_string(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                due: Some("2026-01-10T09:00:00Z".to_string()),
                wait: None,
                scheduled: None,
                recurrence: Some("daily".to_string()),
                until: None,
                udas: vec![],
            })
            .await
            .expect("add recurring task");

        let child_uuid = {
            let mut replica = state.replica.take().expect("replica available");
            let child_uuid = replica
                .all_tasks()
                .await
                .expect("load tasks")
                .into_iter()
                .find_map(|(_, task)| {
                    if task.get_value("parent") == Some(template_uuid.as_str()) {
                        Some(task.get_uuid().to_string())
                    } else {
                        None
                    }
                })
                .expect("child exists");
            state.replica = Some(replica);
            child_uuid
        };

        let err = state
            .update_task(
                child_uuid.clone(),
                UpdateTaskParams {
                    description: None,
                    status: None,
                    project: None,
                    priority: None,
                    due: None,
                    wait: None,
                    scheduled: None,
                    recurrence: Some("".to_string()),
                    until: None,
                    add_tags: vec![],
                    remove_tags: vec![],
                    add_annotation: None,
                    remove_annotations: vec![],
                    add_depends: vec![],
                    remove_depends: vec![],
                    start: None,
                    set_udas: vec![],
                },
            )
            .await
            .expect_err("reject clearing recurrence on recurring child");
        assert!(
            err.to_string()
                .contains("You cannot remove the recurrence from a recurring task"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn completing_recurring_template_is_rejected() {
        let mut state = TaskDb {
            replica: Some(Replica::new(Storage::in_memory())),
            config: Taskrc::default(),
        };

        let template_uuid = state
            .add_task(CreateTaskParams {
                description: "Series".to_string(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                due: Some("2026-01-10T09:00:00Z".to_string()),
                wait: None,
                scheduled: None,
                recurrence: Some("daily".to_string()),
                until: None,
                udas: vec![],
            })
            .await
            .expect("add recurring task");

        let err = state
            .done_task_single(template_uuid.clone())
            .await
            .expect_err("reject completing recurring template");
        assert!(
            err.to_string().contains("cannot be completed"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn completing_series_is_rejected() {
        let mut state = TaskDb {
            replica: Some(Replica::new(Storage::in_memory())),
            config: Taskrc::default(),
        };

        let template_uuid = state
            .add_task(CreateTaskParams {
                description: "Series".to_string(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                due: Some("2026-01-10T09:00:00Z".to_string()),
                wait: None,
                scheduled: None,
                recurrence: Some("daily".to_string()),
                until: None,
                udas: vec![],
            })
            .await
            .expect("add recurring task");

        let err = state
            .done_task_series(template_uuid)
            .expect_err("reject completing recurring series");
        assert!(
            err.to_string()
                .contains("Recurring series cannot be completed as a group"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn create_task_rejects_invalid_due_date() {
        let replica = Replica::new(Storage::in_memory());
        let mut state = TaskDb {
            replica: Some(replica),
            config: Taskrc::default(),
        };

        let result = state
            .add_task(CreateTaskParams {
                description: "Bad due".to_string(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                due: Some("not-a-date".to_string()),
                wait: None,
                scheduled: None,
                recurrence: None,
                until: None,
                udas: vec![],
            })
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn import_rejects_invalid_critical_dates() {
        let replica = Replica::new(Storage::in_memory());
        let mut state = TaskDb {
            replica: Some(replica),
            config: Taskrc::default(),
        };

        let payload = serde_json::to_string(&vec![TaskSnapshot {
            core: crate::models::TaskCore {
                uuid: Uuid::new_v4().to_string(),
                description: "Imported".to_string(),
                status: TaskStatus::Pending,
                project: None,
                priority: None,
                tags: vec![],
                entry: Utc::now().to_rfc3339(),
                modified: Utc::now().to_rfc3339(),
                due: Some("bad-due".to_string()),
                wait: None,
                start: None,
                end: None,
                scheduled: None,
                until: None,
                depends: vec![],
                recurrence: None,
                annotations: vec![],
                udas: vec![],
                parent_uuid: None,
                recurrence_index: None,
            },
            computed: crate::models::TaskComputed {
                urgency: 0.0,
                is_active: false,
                is_blocked: false,
                is_blocking: false,
                is_waiting: false,
                is_recurring_template: false,
                is_recurring_instance: false,
                series_root_uuid: None,
            },
        }])
        .expect("serialize payload");

        let result = state.import_tasks(payload).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn cleanup_detaches_pending_children_only() {
        let mut replica = Replica::new(Storage::in_memory());
        let mut ops = Operations::new();

        let template_uuid = Uuid::new_v4();
        let pending_child_uuid = Uuid::new_v4();
        let completed_child_uuid = Uuid::new_v4();

        let mut template = replica
            .create_task(template_uuid, &mut ops)
            .await
            .expect("create template");
        template
            .set_status(TcStatus::Recurring, &mut ops)
            .expect("set template status");
        template
            .set_value("recur", Some("weekly".to_string()), &mut ops)
            .expect("set template recur");

        let mut pending = replica
            .create_task(pending_child_uuid, &mut ops)
            .await
            .expect("create pending child");
        pending
            .set_status(TcStatus::Pending, &mut ops)
            .expect("set pending status");
        pending
            .set_value("parent", Some(template_uuid.to_string()), &mut ops)
            .expect("set pending parent");
        pending
            .set_value("imask", Some("0".to_string()), &mut ops)
            .expect("set pending imask");
        pending
            .set_value("recur", Some("weekly".to_string()), &mut ops)
            .expect("set pending recur");

        let mut completed = replica
            .create_task(completed_child_uuid, &mut ops)
            .await
            .expect("create completed child");
        completed
            .set_status(TcStatus::Completed, &mut ops)
            .expect("set completed status");
        completed
            .set_value("parent", Some(template_uuid.to_string()), &mut ops)
            .expect("set completed parent");
        completed
            .set_value("imask", Some("1".to_string()), &mut ops)
            .expect("set completed imask");
        completed
            .set_value("recur", Some("weekly".to_string()), &mut ops)
            .expect("set completed recur");

        replica.commit_operations(ops).await.expect("commit setup");

        let changed = cleanup_recurring_children(&mut replica, template_uuid, true)
            .await
            .expect("cleanup should succeed");
        assert!(changed);

        let pending = replica
            .get_task(pending_child_uuid)
            .await
            .expect("load pending")
            .expect("pending exists");
        assert_eq!(pending.get_value("parent"), None);
        assert_eq!(pending.get_value("imask"), None);
        assert_eq!(pending.get_value("recur"), None);

        let completed = replica
            .get_task(completed_child_uuid)
            .await
            .expect("load completed")
            .expect("completed exists");
        let template_uuid_text = template_uuid.to_string();
        assert_eq!(
            completed.get_value("parent"),
            Some(template_uuid_text.as_str())
        );
        assert_eq!(completed.get_value("imask"), Some("1"));
        assert_eq!(completed.get_value("recur"), Some("weekly"));
    }

    #[tokio::test]
    async fn export_returns_all_tasks_full_scan() {
        let mut state = TaskDb {
            replica: Some(Replica::new(Storage::in_memory())),
            config: Taskrc::default(),
        };

        for index in 0..3 {
            state
                .add_task(CreateTaskParams {
                    description: format!("Task {index}"),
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
                })
                .await
                .expect("add task");
        }

        let exported = state
            .export_tasks(false)
            .await
            .expect("export should succeed");
        let tasks: Vec<serde_json::Value> =
            serde_json::from_str(&exported).expect("parse exported payload");
        assert_eq!(tasks.len(), 3);
        assert!(tasks.iter().all(|task| task["status"] == "pending"));
        assert!(tasks.iter().all(|task| task["urgency"].is_number()));
    }
}
