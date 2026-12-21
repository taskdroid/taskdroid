//! unusual_task compatibility tests.
//!
//! Ported from Taskwarrior's `unusual_task.test.py`. Upstream builds each
//! task with `make_tc_task`, which creates it directly in TaskChampion and
//! sets raw properties, bypassing Taskwarrior's validation. The fixture
//! below does the same through the replica; everything after that goes
//! through the library (`get_task` for `info`, `query_tasks` for a report,
//! `stop_tasks`, `update_task`, `export_tasks`).
//!
//! What upstream checks is mostly "the command does not fail on malformed
//! data", plus a few `info` fields. `info` layout and the
//! `test_invalid_dates_info` journal lines ("Wait set to 'wait'") are CLI
//! output and not asserted.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};

/// upstream `make_tc_task(**props)`: create a task in TaskChampion with the
/// given raw properties and no others.
fn make_tc_task(ctx: &mut TestContext, props: &[(&str, &str)]) -> String {
    let replica = ctx.state.replica.as_mut().expect("replica");
    let uuid = Uuid::new_v4();
    let mut ops = Operations::new();
    let mut task = block_on(replica.create_task(uuid, &mut ops)).expect("create_task");
    for (k, v) in props {
        task.set_value(*k, Some(v.to_string()), &mut ops)
            .expect("set_value");
    }
    block_on(replica.commit_operations(ops)).expect("commit");
    uuid.to_string()
}

const INVALID_DATES: &[(&str, &str)] = &[
    ("wait", "wait"),
    ("scheduled", "scheduled"),
    ("start", "start"),
    ("due", "due"),
    ("end", "end"),
    ("until", "until"),
    ("modified", "modified"),
];

/// `<uuid> custom-report`: a report over all tasks must not fail.
fn report(ctx: &mut TestContext) {
    ctx.state
        .query_tasks(Query {
            filter: TaskFilter {
                status: None,
                project: None,
                tags: vec![],
                search_term: None,
            },
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 100,
            },
        })
        .expect("custom-report must not fail");
}

fn now_epoch() -> String {
    Utc::now().timestamp().to_string()
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_empty_task_info
#[test]
fn tw_test_empty_task_info() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, &[]);
    let task = ctx.state.get_task(uuid).expect("info");
    // No Entered / Waiting / Last modified / Start / End / Due / Until.
    assert!(task.core.entry.is_empty(), "entry: {:?}", task.core.entry);
    assert!(task.core.wait.is_none());
    assert!(
        task.core.modified.is_empty(),
        "modified: {:?}",
        task.core.modified
    );
    assert!(task.core.start.is_none());
    assert!(task.core.end.is_none());
    assert!(task.core.due.is_none());
    assert!(task.core.until.is_none());
    // `Status Pending`
    assert_eq!(task.core.status, TaskStatus::Pending);
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_modify_empty_task
#[test]
fn tw_test_modify_empty_task() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, &[]);
    // `<uuid> modify a description +taggy due:tomorrow`
    let due = ctx.due_rfc(1);
    ctx.update(
        &uuid,
        UpdateTaskParams {
            description: Some("a description".to_string()),
            add_tags: vec!["taggy".to_string()],
            due: Some(due),
            ..empty_update()
        },
    )
    .expect("modify");
    let task = ctx.get(&uuid);
    assert_eq!(task.core.description, "a description");
    assert!(user_tags(&task.core.tags).contains(&"taggy"));
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_empty_task_recurring
#[test]
fn tw_test_empty_task_recurring() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, &[("status", "recurring")]);
    let task = ctx.state.get_task(uuid).expect("info");
    assert_eq!(task.core.status, TaskStatus::Recurring);
    report(&mut ctx);
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_recurring_invalid_rtype
#[test]
fn tw_test_recurring_invalid_rtype() {
    let mut ctx = TestContext::new();
    let due = now_epoch();
    let uuid = make_tc_task(
        &mut ctx,
        &[
            ("status", "recurring"),
            ("due", &due),
            ("rtype", "occasional"),
        ],
    );
    let task = ctx.state.get_task(uuid).expect("info");
    assert_eq!(task.core.status, TaskStatus::Recurring);
    report(&mut ctx);
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_recurring_invalid_recur
#[test]
fn tw_test_recurring_invalid_recur() {
    let mut ctx = TestContext::new();
    let due = now_epoch();
    let uuid = make_tc_task(
        &mut ctx,
        &[
            ("status", "recurring"),
            ("due", &due),
            ("rtype", "periodic"),
            ("recur", "xxxxx"),
        ],
    );
    let task = ctx.state.get_task(uuid).expect("info");
    assert_eq!(task.core.status, TaskStatus::Recurring);
    report(&mut ctx);
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_recurring_bad_quarters_rtype
#[test]
fn tw_test_recurring_bad_quarters_rtype() {
    let mut ctx = TestContext::new();
    let due = now_epoch();
    make_tc_task(
        &mut ctx,
        &[
            ("status", "recurring"),
            ("due", &due),
            ("rtype", "periodic"),
            ("recur", "9aq"),
        ],
    );
    report(&mut ctx);
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_invalid_entry_info
#[test]
fn tw_test_invalid_entry_info() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, &[("entry", "abcdef")]);
    let task = ctx.state.get_task(uuid).expect("info");
    // No "Entered" line: an unparseable entry is treated as absent.
    assert!(task.core.entry.is_empty(), "entry: {:?}", task.core.entry);
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_invalid_modified_info
#[test]
fn tw_test_invalid_modified_info() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, &[("modified", "abcdef")]);
    let task = ctx.state.get_task(uuid).expect("info");
    // No "Last modified" line.
    assert!(
        task.core.modified.is_empty(),
        "modified: {:?}",
        task.core.modified
    );
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_invalid_start_info
#[test]
fn tw_test_invalid_start_info() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, &[("start", "abcdef")]);
    ctx.state.get_task(uuid).expect("info");
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_invalid_dates_report
#[test]
fn tw_test_invalid_dates_report() {
    let mut ctx = TestContext::new();
    make_tc_task(&mut ctx, INVALID_DATES);
    report(&mut ctx);
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_invalid_dates_stop
#[test]
fn tw_test_invalid_dates_stop() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, INVALID_DATES);
    ctx.state.stop_tasks(vec![uuid]).expect("stop");
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_invalid_dates_modify
#[test]
fn tw_test_invalid_dates_modify() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, INVALID_DATES);
    // `<uuid> mod a description +tag`
    ctx.update(
        &uuid,
        UpdateTaskParams {
            description: Some("a description".to_string()),
            add_tags: vec!["tag".to_string()],
            ..empty_update()
        },
    )
    .expect("modify");
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_invalid_dates_info
#[test]
fn tw_test_invalid_dates_info() {
    let mut ctx = TestContext::new();
    let uuid = make_tc_task(&mut ctx, INVALID_DATES);
    let task = ctx.state.get_task(uuid).expect("info");
    // No "Entered" and no "Start" line.
    assert!(task.core.entry.is_empty(), "entry: {:?}", task.core.entry);
    assert!(task.core.start.is_none(), "start: {:?}", task.core.start);
}

// upstream: unusual_task.test.py::TestUnusualTasks::test_invalid_dates_export
#[test]
fn tw_test_invalid_dates_export() {
    let mut ctx = TestContext::new();
    make_tc_task(&mut ctx, INVALID_DATES);
    let json = ctx.export(false).expect("export");
    let _: serde_json::Value = serde_json::from_str(&json).expect("export is valid JSON");
}
