//! Compatibility tests for Taskwarrior's `tw-*.test.sh` regression scripts.
//!
//! Each script is one scenario; `task <filter> list` / `count` are
//! `query_tasks` calls with the filter text as the search term, `_get` reads
//! the `get_task` snapshot, and `export` / `import` are the library's.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};

// n/a: tw-1643.test.sh, tw-2550.test.sh
//   Contexts are application state; the library supplies the filter
//   language and taskrc access.
// n/a: tw-1895.test.sh, tw-2189.test.sh, tw-2257.test.sh
//   CLI parsing of `description:`, quoting and `rc.` arguments.
// n/a: tw-2429.test.sh, tw-2514.test.sh
//   The "more urgent" nag, and the journal duration rendered by `info`.

/// `task <filter> list` over the given status: matching descriptions.
fn listed(ctx: &mut TestContext, filter: &str, status: Option<TaskStatus>) -> Vec<String> {
    ctx.state
        .query_tasks(Query {
            filter: TaskFilter {
                status,
                project: None,
                tags: vec![],
                search_term: Some(filter.to_string()),
            },
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 100,
            },
        })
        .expect("query")
        .tasks
        .into_iter()
        .map(|t| t.core.description)
        .collect()
}

fn exported(ctx: &mut TestContext) -> Vec<serde_json::Value> {
    let value: serde_json::Value =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("json");
    value.as_array().expect("array").clone()
}

// upstream: tw-1637.test.sh
#[test]
fn tw_test_tw1637_modify_project() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("a", None, None, None, None);
    // `task 1 mod proj:mod`, `task 1 _project | grep mod`
    ctx.update(
        &uuid,
        UpdateTaskParams {
            project: Some("mod".into()),
            ..empty_update()
        },
    )
    .expect("1 mod proj:mod");
    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("mod"));
}

// upstream: tw-1688.test.sh
#[test]
fn tw_test_tw1688_import_dependency_on_missing_task() {
    let mut ctx = TestContext::new();
    let one = ctx.add("one", None, None, None, None);
    // `task log two depends:1`
    let two = ctx
        .state
        .add_task(CreateTaskParams {
            description: "two".into(),
            status: TaskStatus::Completed,
            ..empty_params()
        })
        .expect("log two");
    ctx.update(
        &two,
        UpdateTaskParams {
            add_depends: vec![one],
            ..empty_update()
        },
    )
    .expect("depends:1");
    // `task /two/ export > JSON`, delete the database, `task import JSON`
    let two_json = exported(&mut ctx)
        .into_iter()
        .find(|t| t["description"] == "two")
        .expect("two exported");
    let mut fresh = TestContext::new();
    fresh
        .import(&serde_json::Value::Array(vec![two_json]).to_string())
        .expect("import a task depending on a missing task");
}

// upstream: tw-1715.test.sh
#[test]
fn tw_test_tw1715_export_due_format() {
    let mut ctx = TestContext::new();
    ctx.add("basetask", Some("2015-09-03T08:00:00Z"), None, None, None);
    let task = &exported(&mut ctx)[0];
    assert_eq!(task["due"], "20150903T080000Z");
}

// upstream: tw-1718.test.sh
#[test]
fn tw_test_tw1718_string_uda_with_math() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.foo.label", "foo");
    ctx.state.config.set("uda.foo.type", "string");
    // `task add bar foo:"3h+10h"`, `task _get 1.foo | grep '3h+10h'`
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "bar".into(),
            udas: vec![UdaPair {
                key: "foo".into(),
                value: "3h+10h".into(),
            }],
            ..empty_params()
        })
        .expect("add");
    let value = ctx
        .get(&uuid)
        .core
        .udas
        .into_iter()
        .find(|u| u.key == "foo")
        .map(|u| u.value);
    assert_eq!(value.as_deref(), Some("3h+10h"));
}

// upstream: tw-1804.test.sh
#[test]
#[ignore = "FAIL: an imported annotation without a description is accepted; upstream rejects the task (\"missing a description\")"]
fn tw_test_tw1804_import_annotation_fields() {
    let mut ctx = TestContext::new();
    let err = ctx
        .import(r#"{"description":"Buy the milk","annotations":[{"entry": 1234567890}]}"#)
        .expect_err("annotation without description must be rejected")
        .to_string();
    assert!(err.contains("missing a description"), "got: {err}");
    assert!(ctx.all_tasks().is_empty(), "`task count` is 0");

    ctx.import(r#"{"description":"Buy the milk","annotations":[{"description":"and Cheese"}]}"#)
        .expect("annotation without entry is accepted");
    assert_eq!(listed(&mut ctx, "", Some(TaskStatus::Pending)).len(), 1);
    assert_eq!(listed(&mut ctx, "milk", Some(TaskStatus::Pending)).len(), 1);
    let task = ctx.all_tasks().pop().expect("task");
    assert_eq!(task.core.annotations.len(), 1);
}

// upstream: tw-1883.test.sh
#[test]
#[ignore = "FAIL: a filter with empty parentheses (`+PENDING ( )`) matches nothing; upstream treats `( )` as an empty group"]
fn tw_test_tw1883_empty_parentheses() {
    let mut ctx = TestContext::new();
    ctx.add("sample", None, None, None, None);
    for filter in ["+PENDING ( )", "( )", "( ( ) )", "( ( ) ( ) )"] {
        assert_eq!(listed(&mut ctx, filter, None), ["sample"], "{filter}");
    }
}

// upstream: tw-1938.test.sh
#[test]
#[ignore = "FAIL: two imported annotations with the same entry collapse into one (taskchampion keys annotations by entry)"]
fn tw_test_tw1938_same_entry_annotations() {
    let mut ctx = TestContext::new();
    ctx.import(
        r#"{"description": "my description", "annotations": [{"entry": "20170813T120000Z", "description": "first"}, {"entry": "20170813T120000Z", "description": "second"}]}"#,
    )
    .expect("import");
    let task = ctx.all_tasks().pop().expect("task");
    assert_eq!(task.core.annotations.len(), 2);
}

// upstream: tw-2124.test.sh
#[test]
fn tw_test_tw2124_hyphenated_search() {
    let mut ctx = TestContext::new();
    ctx.add("foo-bar", None, None, None, None);
    assert_eq!(
        listed(&mut ctx, "foo-bar", Some(TaskStatus::Pending)),
        ["foo-bar"]
    );
}

// upstream: tw-2386.test.sh
#[test]
fn tw_test_tw2386_project_someday() {
    let mut ctx = TestContext::new();
    for (desc, project) in [("first", "someday"), ("second", "bar")] {
        ctx.state
            .add_task(CreateTaskParams {
                description: desc.into(),
                project: Some(project.into()),
                ..empty_params()
            })
            .expect("add");
    }
    assert_eq!(
        listed(&mut ctx, "project:someday", Some(TaskStatus::Pending)),
        ["first"]
    );
}

// upstream: tw-2392.test.sh
#[test]
fn tw_test_tw2392_date_like_project() {
    let mut ctx = TestContext::new();
    for project in ["c.vs.2021-01", "c.vs.2021-11"] {
        ctx.state
            .add_task(CreateTaskParams {
                description: project.into(),
                project: Some(project.into()),
                ..empty_params()
            })
            .expect("add");
        // `task project:<p> _ids` is exactly the task just added.
        assert_eq!(
            listed(
                &mut ctx,
                &format!("project:{project}"),
                Some(TaskStatus::Pending)
            ),
            [project]
        );
    }
}

// upstream: tw-2451.test.sh
#[test]
fn tw_test_tw2451_search_mar() {
    let mut ctx = TestContext::new();
    ctx.add("Participate in the marine search", None, None, None, None);
    ctx.add("Find the pearls", None, None, None, None);
    // `task mar count` == 1 (`mar` is a search term, not March)
    assert_eq!(listed(&mut ctx, "mar", Some(TaskStatus::Pending)).len(), 1);
}

// upstream: tw-2530.test.sh
#[test]
#[ignore = "FAIL: the relative duration `1w` is not resolved to a date in filters, so `wait.before:1w` matches nothing"]
fn tw_test_tw2530_wait_before() {
    let mut ctx = TestContext::new();
    let week = ctx.due_rfc(7);
    ctx.add("this should INDEED show up", None, None, None, Some(&week));
    ctx.add("this should NOT show up", None, None, None, None);
    let all = listed(&mut ctx, "wait.before:1w", None);
    assert!(!all.iter().any(|d| d.contains("NOT")), "{all:?}");
    assert!(all.iter().any(|d| d.contains("INDEED")), "{all:?}");
    assert_eq!(all.len(), 1);
}

// upstream: tw-2581.test.sh
#[test]
#[ignore = "FAIL: saving the taskrc keeps the trailing comment but drops the whitespace before it (`weekstart=Sunday# Europe standard`)"]
fn tw_test_tw2581_config_keeps_comment() {
    let path = std::env::temp_dir().join(format!(
        "tw_rs_tw2581_{}_{:?}.taskrc",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&path, "weekstart=Monday  # Europe standard\n").expect("write taskrc");
    let mut ctx = TestContext::new();
    let mut config = Taskrc::new();
    config.parse_file(&path).expect("parse taskrc");
    config.set_file_path(path.clone());
    ctx.state.config = config;

    // `task config weekstart Sunday`
    ctx.state
        .set_config_value("weekstart".into(), "Sunday".into())
        .expect("config weekstart Sunday");
    let content = std::fs::read_to_string(&path).expect("read taskrc");
    let _ = std::fs::remove_file(&path);
    assert!(
        content
            .lines()
            .any(|l| l == "weekstart=Sunday  # Europe standard"),
        "taskrc: {content:?}"
    );
}

// upstream: tw-3102.test.sh
//
// `add modtest modified:yesterday` cannot be expressed: CreateTaskParams has
// no `modified`, and taskchampion stamps `modified` on every write (import
// included). The task is added normally and the start happens a second
// later, past `modified`'s one-second resolution.
#[test]
fn tw_test_tw3102_start_updates_modified() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("modtest", None, None, None, None);
    let old_modified = ctx.get(&uuid).core.modified;
    std::thread::sleep(std::time::Duration::from_millis(1100));
    ctx.state.start_tasks(vec![uuid.clone()]).expect("1 start");
    assert_ne!(ctx.get(&uuid).core.modified, old_modified);
}

// upstream: tw-3109.test.sh
#[test]
fn tw_test_tw3109_clear_end_on_reopen() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("emptyval", None, None, None, None);
    ctx.done(&uuid).expect("1 done");
    // `task 1 mod end: status:pending`
    ctx.update(
        &uuid,
        UpdateTaskParams {
            status: Some(TaskStatus::Pending),
            ..empty_update()
        },
    )
    .expect("1 mod end: status:pending");
    assert_eq!(ctx.get(&uuid).core.end, None);
}
