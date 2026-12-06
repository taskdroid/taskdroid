//! Command-scenario compatibility tests.
//!
//! Ported from Taskwarrior's `bulk`, `count`, `limit`, `oldest`, `start` and
//! `tw-3527` upstream tests. CLI-only assertions (confirmation prompts, report formatting, `_get`
//! output wording) are replaced with assertions on task state, query
//! pagination, export JSON and start/stop behaviour.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, QueryResult, SortField, SortSpec, TaskFilter};

// n/a: commands.test.py::*
//   CLI dispatch and report rendering.
// n/a: bulk.test.py::TestBulk::{test_bulk_confirmations_single_confirmation_off,
//      test_bulk_confirmations_single_confirmation_on,
//      test_bulk_confirmations_double_confirmation_off,
//      test_bulk_confirmations_double_confirmation_on,
//      test_bulk_confirmations_bulk_confirmation_off, test_bulk_delete_no_tests,
//      test_bulk_delete_all_tests, test_bulk_delete_quit_tests},
//      bulk.test.py::TestBugBulk::test_bulk_quit
//   The confirmation prompts of bulk commands and their answers.

fn all_filter() -> TaskFilter {
    TaskFilter {
        status: None,
        project: None,
        tags: vec![],
        search_term: None,
    }
}

fn query(
    ctx: &mut TestContext,
    filter: TaskFilter,
    sort: SortField,
    descending: bool,
    offset: usize,
    limit: usize,
) -> QueryResult {
    ctx.state
        .query_tasks(Query {
            filter,
            sort: SortSpec {
                field: sort,
                descending,
            },
            pagination: Pagination { offset, limit },
        })
        .expect("query_tasks must not error")
}

fn descriptions(result: &QueryResult) -> Vec<String> {
    result
        .tasks
        .iter()
        .map(|t| t.core.description.clone())
        .collect()
}

/// Read the `active` report through `get_task`, rather than raw storage.
fn active_descriptions(ctx: &mut TestContext, uuids: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for uuid in uuids {
        let task = ctx.get(uuid);
        if task.computed.is_active {
            names.push(task.core.description);
        }
    }
    names.sort();
    names
}

// ==================================================================
// bulk.test.py
// ==================================================================

// upstream: bulk.test.py::TestBugBulk::test_bulk_all
#[test]
fn tw_test_bulk_modify_project_and_priority() {
    let mut ctx = TestContext::new();

    // `add t1 pro:p1 pri:H` ... `add t6 due:saturday`.
    let mut uuids = Vec::new();
    for i in 1..=6 {
        let (project, priority) = match i {
            1 => (Some("p1"), Some("H")),
            2 => (Some("p1"), Some("M")),
            3 => (Some("p1"), Some("L")),
            _ => (None, None),
        };
        uuids.push(
            ctx.state
                .add_task(CreateTaskParams {
                    description: format!("t{i}"),
                    project: project.map(str::to_string),
                    priority: priority.map(str::to_string),
                    ..empty_params()
                })
                .expect("add task"),
        );
    }

    // `4 5 6 modify pro:p1 pri:M` with an "all" confirmation: all three
    // targeted tasks receive both fields.
    for uuid in &uuids[3..] {
        ctx.update(
            uuid,
            UpdateTaskParams {
                project: Some("p1".into()),
                priority: Some("M".into()),
                ..empty_update()
            },
        )
        .expect("bulk modify");
    }

    for uuid in &uuids[3..] {
        let task = ctx.get(uuid);
        assert_eq!(task.core.project.as_deref(), Some("p1"), "bulk project");
        assert_eq!(task.core.priority.as_deref(), Some("M"), "bulk priority");
    }

    // The first three tasks are untouched by the bulk operation.
    assert_eq!(ctx.get(&uuids[0]).core.priority.as_deref(), Some("H"));
    assert_eq!(ctx.get(&uuids[1]).core.priority.as_deref(), Some("M"));
    assert_eq!(ctx.get(&uuids[2]).core.priority.as_deref(), Some("L"));
}

// upstream: bulk.test.py::TestBulk::test_bulk_confirmations_bulk_confirmation_on
#[test]
fn tw_test_bulk_delete_multiple_tasks() {
    let mut ctx = TestContext::new();
    let uuids: Vec<String> = (1..=3)
        .map(|i| ctx.add(&format!("task {i}"), None, None, None, None))
        .collect();

    // `1-3 delete rc.confirmation:0` with "y" for every task: all three
    // tasks end up deleted (and are hidden from a plain export).
    ctx.state.delete_tasks(uuids.clone()).expect("bulk delete");
    for uuid in &uuids {
        assert_eq!(ctx.get(uuid).core.status, TaskStatus::Deleted);
    }

    let visible: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("parse export");
    assert!(visible.is_empty(), "deleted tasks are not exported");
    let with_deleted: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(true).expect("export all")).expect("parse export");
    assert_eq!(with_deleted.len(), 3, "export --include-deleted keeps them");
}

// ==================================================================
// count.test.py
// ==================================================================

// upstream: count.test.py::TestCount::test_count_unfiltered
// upstream: count.test.py::TestCount::test_count_filtered
#[test]
fn tw_test_count_unfiltered_and_by_status() {
    let mut ctx = TestContext::new();
    let one = ctx.add("one", None, None, None, None);
    let two = ctx
        .state
        .add_task(CreateTaskParams {
            description: "two".into(),
            status: TaskStatus::Completed,
            ..empty_params()
        })
        .expect("log two");
    let _three = ctx.add("three", None, None, None, None);
    ctx.delete_single(&one).expect("delete task one");

    // `task count` sees all three tasks, deleted included.
    let all = query(&mut ctx, all_filter(), SortField::Urgency, true, 0, 100);
    assert_eq!(all.total, 3, "`task count` includes deleted");
    assert_eq!(all.tasks.len(), 3);
    assert!(ctx.get(&two).core.end.is_some(), "logged task has end date");

    for (status, expected) in [
        (TaskStatus::Pending, 1),
        (TaskStatus::Completed, 1),
        (TaskStatus::Deleted, 1),
    ] {
        let result = query(
            &mut ctx,
            TaskFilter {
                status: Some(status),
                ..all_filter()
            },
            SortField::Urgency,
            true,
            0,
            100,
        );
        assert_eq!(result.total, expected, "count status {status:?}");
        assert_eq!(result.tasks.len(), expected);
    }
}

// ==================================================================
// limit.test.py
// ==================================================================

// upstream: limit.test.py::TestLimit::test_limit
#[test]
#[ignore = "FAIL: TaskDb::query_tasks applies Pagination.limit=0 as take(0) (db.rs:141) instead of Taskwarrior's 'no limit', so `ls limit:0` shows 0 of 30 tasks"]
fn tw_test_limit() {
    let mut ctx = TestContext::new();
    // upstream's descriptions, typo included.
    for name in [
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "severnteen",
        "eighteen",
        "nineteen",
        "twenty",
        "twenty one",
        "twenty two",
        "twenty three",
        "twenty four",
        "twenty five",
        "twenty six",
        "twenty seven",
        "twenty eight",
        "twenty nine",
        "thirty",
    ] {
        ctx.add(name, None, None, None, None);
    }

    // `ls` -> "30 tasks"
    let ls = query(&mut ctx, all_filter(), SortField::Urgency, true, 0, 100);
    assert_eq!(ls.total, 30);
    assert_eq!(ls.tasks.len(), 30);

    // `ls limit:0` -> "30 tasks" (no limit)
    let unlimited = query(&mut ctx, all_filter(), SortField::Urgency, true, 0, 0);
    assert_eq!(unlimited.total, 30);
    assert_eq!(unlimited.tasks.len(), 30, "limit:0 disables the limit");

    // `ls limit:3` -> "30 tasks, 3 shown"
    let three = query(&mut ctx, all_filter(), SortField::Urgency, true, 0, 3);
    assert_eq!(three.total, 30);
    assert_eq!(three.tasks.len(), 3);

    // `ls limit:page` -> "30 tasks, truncated to 22 lines": a 24-line
    // terminal leaves 22 lines, i.e. a page of 22 tasks.
    let page = query(&mut ctx, all_filter(), SortField::Urgency, true, 0, 22);
    assert_eq!(page.total, 30);
    assert_eq!(page.tasks.len(), 22);
}

// ==================================================================
// oldest.test.py
//
// `task add ... entry:<timestamp>` is not exposed by CreateTaskParams, so
// the eleven tasks are seeded through `import` with the same entry dates.
// `oldest`/`newest` map to SortField::Created ascending/descending.
// ==================================================================

fn seed_oldest_tasks(ctx: &mut TestContext) {
    let names = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    ];
    let mut payload = String::from("[");
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            payload.push(',');
        }
        let entry = format!("20150710T10{:02}00Z", 30 + i);
        let uuid = format!("{:08x}-0000-4000-8000-{:012x}", i + 1, i + 1);
        payload.push_str(&format!(
            r#"{{"uuid":"{uuid}","description":"{name}","status":"pending","entry":"{entry}"}}"#
        ));
    }
    payload.push(']');
    assert_eq!(ctx.import(&payload).expect("import entries"), 11);
}

// upstream: oldest.test.py::TestOldestAndNewest::test_oldest_ten
// upstream: oldest.test.py::TestOldestAndNewest::test_oldest_three
// upstream: oldest.test.py::TestOldestAndNewest::test_newest_ten
// upstream: oldest.test.py::TestOldestAndNewest::test_newest_three
#[test]
fn tw_test_oldest_and_newest_by_entry_date() {
    let mut ctx = TestContext::new();
    seed_oldest_tasks(&mut ctx);

    let names_by = |ctx: &mut TestContext, sort: SortField, descending: bool, limit: usize| {
        descriptions(&query(ctx, all_filter(), sort, descending, 0, limit))
    };

    // `oldest limit:10` and `oldest limit:3`.
    assert_eq!(
        names_by(&mut ctx, SortField::Created, false, 10),
        [
            "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"
        ]
    );
    assert_eq!(
        names_by(&mut ctx, SortField::Created, false, 3),
        ["one", "two", "three"]
    );

    // `newest limit:10` and `newest limit:3` (newest first).
    assert_eq!(
        names_by(&mut ctx, SortField::Created, true, 10),
        [
            "eleven", "ten", "nine", "eight", "seven", "six", "five", "four", "three", "two"
        ]
    );
    assert_eq!(
        names_by(&mut ctx, SortField::Created, true, 3),
        ["eleven", "ten", "nine"]
    );
}

// ==================================================================
// start.test.py
// ==================================================================

// upstream: start.test.py::TestStart::test_start_stop
#[test]
fn tw_test_start_stop_active_tasks() {
    let mut ctx = TestContext::new();
    let one = ctx.add("one", None, None, None, None);
    let two = ctx.add("two", None, None, None, None);

    assert!(
        active_descriptions(&mut ctx, &[one.clone(), two.clone()]).is_empty(),
        "`active` is empty"
    );

    ctx.state
        .start_tasks(vec![one.clone(), two.clone()])
        .expect("start both");
    assert_eq!(
        active_descriptions(&mut ctx, &[one.clone(), two.clone()]),
        vec!["one", "two"]
    );
    assert!(ctx.get(&one).core.start.is_some());

    ctx.state.stop_tasks(vec![one.clone()]).expect("stop one");
    assert_eq!(
        active_descriptions(&mut ctx, &[one.clone(), two.clone()]),
        vec!["two"]
    );

    ctx.state.stop_tasks(vec![two.clone()]).expect("stop two");
    assert!(active_descriptions(&mut ctx, &[one.clone(), two.clone()]).is_empty());

    ctx.done(&two).expect("done two");
    assert_eq!(ctx.get(&two).core.status, TaskStatus::Completed);
    let pending = query(
        &mut ctx,
        TaskFilter {
            status: Some(TaskStatus::Pending),
            ..all_filter()
        },
        SortField::Urgency,
        true,
        0,
        100,
    );
    assert_eq!(descriptions(&pending), vec!["one"]);
    assert_eq!(pending.total, 1, "completed task is no longer pending");
}

// upstream: start.test.py::TestStart::test_start_remove_end
#[test]
#[ignore = "FAIL: set_active_for_tasks calls taskchampion Task::start(), which only sets 'start'; it leaves the 'end' timestamp in place"]
fn tw_test_start_removes_end_timestamp() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", None, None, None, None);
    ctx.done(&uuid).expect("done");
    assert!(ctx.get(&uuid).core.end.is_some(), "completed task has end");

    ctx.state.start_tasks(vec![uuid.clone()]).expect("start");
    let task = ctx.get(&uuid);
    assert_eq!(task.core.status, TaskStatus::Pending, "start reactivates");
    assert!(task.core.end.is_none(), "start clears end timestamp");
}

// upstream: start.test.py::TestStart::test_journal_time
#[test]
#[ignore = "FAIL: start_tasks/stop_tasks ignore journal.time; no 'Started task'/'Stopped task' annotations are created"]
fn tw_test_journal_time() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("journal.time", "1");
    let uuid = ctx.add("one", None, None, None, None);

    ctx.state.start_tasks(vec![uuid.clone()]).expect("start");
    let task = ctx.get(&uuid);
    assert!(
        task.core
            .annotations
            .iter()
            .any(|a| a.description.contains("Started task")),
        "default start annotation"
    );
    ctx.state.stop_tasks(vec![uuid.clone()]).expect("stop");
    let task = ctx.get(&uuid);
    assert!(
        task.core
            .annotations
            .iter()
            .any(|a| a.description.contains("Stopped task")),
        "default stop annotation"
    );
}

// upstream: start.test.py::TestStart::test_journal_annotations
#[test]
#[ignore = "FAIL: start_tasks/stop_tasks ignore journal.time.start.annotation and journal.time.stop.annotation; the custom annotation text is never stored"]
fn tw_test_journal_annotations() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("journal.time", "1");
    ctx.state
        .config
        .set("journal.time.start.annotation", "Nu kör vi");
    ctx.state
        .config
        .set("journal.time.stop.annotation", "Nu stannar vi");
    let uuid = ctx.add("one", None, None, None, None);

    ctx.state.start_tasks(vec![uuid.clone()]).expect("start");
    assert!(
        ctx.get(&uuid)
            .core
            .annotations
            .iter()
            .any(|a| a.description == "Nu kör vi"),
        "custom start annotation"
    );
    ctx.state.stop_tasks(vec![uuid.clone()]).expect("stop");
    assert!(
        ctx.get(&uuid)
            .core
            .annotations
            .iter()
            .any(|a| a.description == "Nu stannar vi"),
        "custom stop annotation"
    );
}

// upstream: start.test.py::TestActiveTaskHandling::test_start_completed
#[test]
#[ignore = "FAIL: start_tasks does not reset status from Completed to Pending (taskchampion Task::start only sets 'start')"]
fn tw_test_start_completed_task_becomes_pending() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", None, None, None, None);
    ctx.done(&uuid).expect("done");
    assert_eq!(ctx.get(&uuid).core.status, TaskStatus::Completed);

    ctx.state.start_tasks(vec![uuid.clone()]).expect("start");
    assert_eq!(
        ctx.get(&uuid).core.status,
        TaskStatus::Pending,
        "starting a completed task makes it pending"
    );
}

// upstream: start.test.py::TestActiveTaskHandling::test_start_deleted
#[test]
#[ignore = "FAIL: start_tasks does not reset status from Deleted to Pending (taskchampion Task::start only sets 'start')"]
fn tw_test_start_deleted_task_becomes_pending() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", None, None, None, None);
    ctx.delete_single(&uuid).expect("delete");
    assert_eq!(ctx.get(&uuid).core.status, TaskStatus::Deleted);

    ctx.state.start_tasks(vec![uuid.clone()]).expect("start");
    assert_eq!(
        ctx.get(&uuid).core.status,
        TaskStatus::Pending,
        "starting a deleted task makes it pending"
    );
}

// upstream: start.test.py::TestActiveTaskHandling::test_start_nothing
#[test]
#[ignore = "FAIL: set_active_for_tasks silently ignores UUIDs that do not exist (db.rs:1229) and returns Ok; `999 start` must be rejected with 'No tasks specified.'"]
fn tw_test_start_nothing() {
    let mut ctx = TestContext::new();
    // `999 start`: the selector matches no task.  UUID-based translation:
    // a well-formed UUID that is not in the database.
    let missing = "99999999-9999-4999-8999-999999999999";
    let result = ctx.state.start_tasks(vec![missing.to_string()]);
    assert!(result.is_err(), "starting no task must be rejected");
}

// upstream: start.test.py::TestActiveTaskHandling::test_start_started
#[test]
#[ignore = "FAIL: set_active_for_tasks silently no-ops when the task is already active (db.rs:1233 `!task.is_active()`); no conflict error is returned"]
fn tw_test_start_already_started_is_rejected() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", None, None, None, None);
    ctx.state
        .start_tasks(vec![uuid.clone()])
        .expect("first start");

    let result = ctx.state.start_tasks(vec![uuid]);
    assert!(result.is_err(), "starting an active task must be rejected");
}

// upstream: start.test.py::TestFeature608::test_done_stop
#[test]
#[ignore = "FAIL: completing an active task leaves its `start` in place; Taskwarrior stops the task on done"]
fn tw_test_done_stop() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);
    ctx.state.start_tasks(vec![uuid.clone()]).expect("1 start");
    let exported = |ctx: &mut TestContext| -> serde_json::Value {
        let all: serde_json::Value =
            serde_json::from_str(&ctx.export(false).expect("export")).expect("json");
        all.as_array().expect("array")[0].clone()
    };
    let task = exported(&mut ctx);
    assert!(task.get("start").is_some(), "{task}");
    assert!(task.get("end").is_none(), "{task}");

    ctx.done(&uuid).expect("1 done");
    let task = exported(&mut ctx);
    assert!(task.get("start").is_none(), "{task}");
    assert!(task.get("end").is_some(), "{task}");
}

// ==================================================================
// tw-3527.test.py
// ==================================================================

// Twenty-six completed tasks with identical descriptions and distinct tags
// must produce byte-identical exports across repeated calls.
// upstream: tw-3527.test.py::TestExport::test_export_stability_for_multiple_id_0
#[test]
fn tw_test_export_stability_many_completed_tasks() {
    let mut ctx = TestContext::new();
    for letter in 'a'..='z' {
        let uuid = ctx
            .state
            .add_task(CreateTaskParams {
                description: "test_task".into(),
                tags: vec![letter.to_string()],
                ..empty_params()
            })
            .expect("add test_task");
        ctx.done(&uuid).expect("done test_task");
    }

    let first = ctx.export(false).expect("first export");
    let second = ctx.export(false).expect("second export");
    assert_eq!(first, second, "repeated export must be byte-identical");

    let parsed: Vec<serde_json::Value> = serde_json::from_str(&first).expect("parse exported JSON");
    assert_eq!(parsed.len(), 26, "all twenty-six tasks are exported");
}
