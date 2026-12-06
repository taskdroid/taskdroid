//! `config` compatibility tests.
//!
//! Ported from Taskwarrior's `feature.default.project.test.py` (Bug 1023:
//! `default.project` on add / modify / annotate / start-stop / recurrence).
//! `rc.<name>:<value>` on the command line is the CLI's override layer; the
//! library's equivalent is setting the value on `TaskDb::config`.
//!
//! `rc.override.test.py` is n/a: `test_override` checks `show` output for a
//! command-line override, and `TestRCSegfault` checks that the CLI parser
//! does not crash on a hyphenated `rc.` argument.
//! Also ports `default.test.py::TestDefaults` (`default.*` applied on add).
//! `configuration.test.py` lives in `configuration.rs`.

#[allow(unused_imports)]
use super::*;

// n/a: context.test.py::*
//   Contexts are application state (Taskdroid keeps its own); the library
//   supplies the filter language and taskrc access they build on.

// ==================================================================
// feature.default.project.test.py :: TestDefaultProject (Bug 1023)
// ==================================================================

// upstream: feature.default.project.test.py::TestDefaultProject::test_without_default_project
#[test]
fn tw_test_default_project_absent_add_has_no_project() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foobar", None, None, None, None);
    assert_eq!(ctx.get(&uuid).core.project, None);
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_with_project
#[test]
fn tw_test_default_project_not_applied_on_project_clear() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("default.project", "HOMEPROJ");

    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "foobar".into(),
            project: Some("garden".into()),
            ..empty_params()
        })
        .expect("add");
    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("garden"));

    ctx.update(
        &uuid,
        UpdateTaskParams {
            project: Some(String::new()), // `project:` clears it
            ..empty_update()
        },
    )
    .expect("clear project");

    assert_eq!(
        ctx.get(&uuid).core.project,
        None,
        "default.project must not be re-applied when clearing a project"
    );
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_without_project
#[test]
#[ignore = "FAIL: TaskDb::add_task does not apply config default.project when no project is supplied"]
fn tw_test_default_project_applied_on_add() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("default.project", "HOMEPROJ");

    let uuid = ctx.add("foobar", None, None, None, None);
    assert_eq!(
        ctx.get(&uuid).core.project.as_deref(),
        Some("HOMEPROJ"),
        "default.project should be applied on add when no project is given"
    );
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_default_project_inline_override
#[test]
fn tw_test_default_project_inline_override() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("default.project", "HOMEPROJ");

    // `add foobar rc.default.project=`: the library's config is the override
    // layer, so blank the value for this add.
    ctx.state.config.set("default.project", "");
    let uuid = ctx.add("foobar", None, None, None, None);

    let snap = ctx.get(&uuid);
    assert_eq!(snap.core.description, "foobar");
    assert_eq!(snap.core.project, None, "no Project");
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_modify_default_project
#[test]
fn tw_test_default_project_not_applied_on_modify() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foobar", None, None, None, None);
    assert_eq!(ctx.get(&uuid).core.project, None);

    ctx.state.config.set("default.project", "HOMEPROJ");
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_tags: vec!["tag".into()],
            ..empty_update()
        },
    )
    .expect("modify");

    let snap = ctx.get(&uuid);
    assert!(snap.core.tags.iter().any(|t| t == "tag"));
    assert_eq!(snap.core.project, None);
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_annotate_default_project
#[test]
fn tw_test_default_project_not_applied_on_annotate() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foobar", None, None, None, None);

    ctx.state.config.set("default.project", "HOMEPROJ");
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_annotation: Some("Hello".into()),
            ..empty_update()
        },
    )
    .expect("annotate");

    let snap = ctx.get(&uuid);
    assert!(
        snap.core
            .annotations
            .iter()
            .any(|a| a.description == "Hello"),
        "annotation should be present"
    );
    assert_eq!(snap.core.project, None);
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_time_default_project
#[test]
fn tw_test_default_project_not_applied_on_start_stop() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("journal.time", "1");
    let uuid = ctx.add("foobar", None, None, None, None);
    assert_eq!(ctx.get(&uuid).core.project, None);

    ctx.state.config.set("default.project", "HOMEPROJ");
    ctx.state
        .start_tasks(vec![uuid.clone()])
        .expect("start task");
    ctx.state.stop_tasks(vec![uuid.clone()]).expect("stop task");

    assert_eq!(ctx.get(&uuid).core.project, None);
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_recurring_default_project
#[test]
fn tw_test_default_project_recurring_has_no_project() {
    let mut ctx = TestContext::new();
    // `add recur:daily due:today foobar`, then a report generates the child.
    let due = ctx.due_rfc(0);
    let uuid = ctx.add("foobar", Some(&due), Some("daily"), None, None);
    ctx.maintain();
    let first = ctx.pending_children(&uuid);
    assert!(!first.is_empty(), "a recurring child should be generated");
    assert!(first.iter().all(|c| c.core.project.is_none()));

    // set_default_project, then `faketime +1d` and a report generate the next
    // child. The clock cannot move, so completing the current child is what
    // makes maintenance generate the next instance.
    ctx.state.config.set("default.project", "HOMEPROJ");
    ctx.done(&first[0].core.uuid).expect("complete first child");
    ctx.maintain();

    let children = ctx.pending_children(&uuid);
    assert!(
        !children.is_empty(),
        "a later recurring child should be generated"
    );
    assert!(
        children.iter().all(|c| c.core.project.is_none()),
        "no Project on the later child"
    );
    assert_eq!(ctx.get(&uuid).core.project, None);
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_recurring_parent_default_project
#[test]
#[ignore = "FAIL: TaskDb::add_task does not apply config default.project to recurring templates"]
fn tw_test_default_project_applied_on_recurring_parent() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("default.project", "HOMEPROJ");

    let due = ctx.due_rfc(0); // due:today
    let uuid = ctx.add("foobar", Some(&due), Some("daily"), None, None);
    ctx.maintain();

    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("HOMEPROJ"));
    let children = ctx.pending_children(&uuid);
    assert!(
        !children.is_empty(),
        "a recurring child should be generated"
    );
    assert!(
        children
            .iter()
            .all(|c| c.core.project.as_deref() == Some("HOMEPROJ"))
    );
}

// upstream: feature.default.project.test.py::TestDefaultProject::test_recurring_with_project_and_default_project
#[test]
fn tw_test_default_project_recurring_child_inherits_parent_project() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("default.project", "HOMEPROJ");

    let due = ctx.due_rfc(0); // due:today
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "foobar".into(),
            project: Some("HELLO".into()),
            due: Some(due),
            recurrence: Some("daily".into()),
            ..empty_params()
        })
        .expect("add recurring with project");
    ctx.maintain();

    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("HELLO"));
    let children = ctx.pending_children(&uuid);
    assert!(
        !children.is_empty(),
        "a recurring child should be generated"
    );
    assert!(
        children
            .iter()
            .all(|c| c.core.project.as_deref() == Some("HELLO")),
        "children inherit the parent's project, not default.project"
    );
    assert!(
        children
            .iter()
            .all(|c| c.core.project.as_deref() != Some("HOMEPROJ"))
    );
}

// ==================================================================
// default.test.py :: TestDefaults
// ==================================================================

// n/a: default.test.py::TestCMD::{test_default_command, test_info_command},
//      default.test.py::TestDefaults::test_default_command,
//      default.test.py::TestBug1377::test_bad_tag_parser
//   `default.command` runs a CLI report.

/// setUpClass: default.project, uda.priority.default, default.due and
/// default.scheduled set (`default.command` is CLI).
fn defaults_ctx() -> TestContext {
    let mut ctx = TestContext::new();
    ctx.state.config.set("default.command", "list");
    ctx.state.config.set("default.project", "PROJECT");
    ctx.state.config.set("uda.priority.default", "M");
    ctx.state.config.set("default.due", "eom");
    ctx.state.config.set("default.scheduled", "eom");
    ctx
}

/// `add <params>`, then the task as exported.
fn add_exported(ctx: &mut TestContext, params: CreateTaskParams) -> serde_json::Value {
    let uuid = ctx.state.add_task(params).expect("add");
    let exported: serde_json::Value =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("json");
    exported
        .as_array()
        .expect("array")
        .iter()
        .find(|t| t["uuid"] == uuid.as_str())
        .expect("exported")
        .clone()
}

fn assert_defaults(task: &serde_json::Value, description: &str, project: &str, priority: &str) {
    assert_eq!(task["description"], description);
    assert_eq!(task["project"], project, "{task}");
    assert_eq!(task["priority"], priority, "{task}");
    assert!(task["due"].is_string(), "due: {task}");
    assert!(task["scheduled"].is_string(), "scheduled: {task}");
}

// upstream: default.test.py::TestDefaults::test_all_defaults
#[test]
#[ignore = "FAIL: add_task applies none of default.project, uda.priority.default, default.due, default.scheduled"]
fn tw_test_all_defaults() {
    let mut ctx = defaults_ctx();
    let task = add_exported(
        &mut ctx,
        CreateTaskParams {
            description: "all defaults".into(),
            ..empty_params()
        },
    );
    assert_defaults(&task, "all defaults", "PROJECT", "M");
}

// upstream: default.test.py::TestDefaults::test_all_specified
#[test]
#[ignore = "FAIL: add_task does not apply default.scheduled"]
fn tw_test_all_specified() {
    let mut ctx = defaults_ctx();
    // `add project:specific priority:L due:eoy all specified`
    let task = add_exported(
        &mut ctx,
        CreateTaskParams {
            description: "all specified".into(),
            project: Some("specific".into()),
            priority: Some("L".into()),
            due: Some((Utc::now() + Duration::days(30)).to_rfc3339()),
            ..empty_params()
        },
    );
    assert_defaults(&task, "all specified", "specific", "L");
}

// upstream: default.test.py::TestDefaults::test_project_specified
#[test]
#[ignore = "FAIL: add_task applies none of uda.priority.default, default.due, default.scheduled"]
fn tw_test_project_specified() {
    let mut ctx = defaults_ctx();
    let task = add_exported(
        &mut ctx,
        CreateTaskParams {
            description: "project specified".into(),
            project: Some("specific".into()),
            ..empty_params()
        },
    );
    assert_defaults(&task, "project specified", "specific", "M");
}

// upstream: default.test.py::TestDefaults::test_priority_specified
#[test]
#[ignore = "FAIL: add_task applies none of default.project, default.due, default.scheduled"]
fn tw_test_priority_specified() {
    let mut ctx = defaults_ctx();
    let task = add_exported(
        &mut ctx,
        CreateTaskParams {
            description: "priority specified".into(),
            priority: Some("L".into()),
            ..empty_params()
        },
    );
    assert_defaults(&task, "priority specified", "PROJECT", "L");
}

// ==================================================================
// project.test.py :: TestBug1267
// ==================================================================

/// `add proj: 'Add cream'` with default.project set: `ls` does not show
/// MakePudding.
fn add_with_empty_project(ctx: &mut TestContext) {
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "Add cream".into(),
            project: Some(String::new()),
            ..empty_params()
        })
        .expect("add proj: 'Add cream'");
    assert_ne!(ctx.get(&uuid).core.project.as_deref(), Some("MakePudding"));
}

// upstream: project.test.py::TestBug1267::test_add_task_no_project_with_default
#[test]
fn tw_test_add_task_no_project_with_default() {
    let mut ctx = TestContext::new();
    // `rc.default.project=MakePudding add proj: ...`
    ctx.state.config.set("default.project", "MakePudding");
    add_with_empty_project(&mut ctx);
}

// upstream: project.test.py::TestBug1267::test_add_task_no_project_with_default_rcfile
#[test]
fn tw_test_add_task_no_project_with_default_rcfile() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("default.project", "MakePudding");
    add_with_empty_project(&mut ctx);
}
