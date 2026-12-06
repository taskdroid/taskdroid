//! dependencies compatibility tests.
//!
//! Ported from Taskwarrior's `dependencies.test.py`. `N modify dep:X` is
//! `update_task` with `add_depends` (`dep:-X` is `remove_depends`); task ids
//! are uuids at the library level. `_get N.tags.BLOCKED` reads the virtual
//! tags on the `get_task` snapshot. Feedback lines (`Unblocked ...`, `Task 2
//! already depends on task 1.`) and CLI identifier syntax (id ranges, mixed
//! id/uuid lists, short uuids) are n/a.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};

const MISSING: &str = "00000000-0000-0000-0000-000000000099";

/// `N modify dep:<add>,-<remove>`
fn modify_dep(
    ctx: &mut TestContext,
    uuid: &str,
    add: &[&String],
    remove: &[&String],
) -> Result<()> {
    ctx.update(
        uuid,
        UpdateTaskParams {
            add_depends: add.iter().map(|s| s.to_string()).collect(),
            remove_depends: remove.iter().map(|s| s.to_string()).collect(),
            ..empty_update()
        },
    )
}

/// `_get N.tags.<tag>` is non-empty.
fn has_tag(ctx: &mut TestContext, uuid: &str, tag: &str) -> bool {
    ctx.get(uuid).core.tags.iter().any(|t| t == tag)
}

/// `export`, as JSON objects keyed by uuid.
fn exported(ctx: &mut TestContext) -> Vec<serde_json::Value> {
    let value: serde_json::Value =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("json");
    value.as_array().expect("array").clone()
}

fn export_one(ctx: &mut TestContext, uuid: &str) -> serde_json::Value {
    exported(ctx)
        .into_iter()
        .find(|t| t["uuid"] == uuid)
        .expect("exported task")
}

fn add_n(ctx: &mut TestContext, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|n| ctx.add(n, None, None, None, None))
        .collect()
}

// ==================================================================
// dependencies.test.py :: TestDependencies
// ==================================================================

/// setUp: `add one`, `add two`.
fn setup() -> (TestContext, String, String) {
    let mut ctx = TestContext::new();
    let one = ctx.add("one", None, None, None, None);
    let two = ctx.add("two", None, None, None, None);
    (ctx, one, two)
}

// upstream: dependencies.test.py::TestDependencies::test_removing_missing_dep
#[test]
#[ignore = "FAIL: removing a dependency the task does not have succeeds silently; upstream fails with \"Could not delete a dependency on task 2 - not found.\""]
fn tw_test_removing_missing_dep() {
    let (mut ctx, one, two) = setup();
    // `1 modify dep:-2`
    let err = modify_dep(&mut ctx, &one, &[], &[&two])
        .expect_err("1 modify dep:-2 must fail")
        .to_string();
    assert!(
        err.contains("Could not delete a dependency on task") && err.contains("- not found."),
        "got: {err}"
    );
}

// n/a: dependencies.test.py::TestDependencies::test_add_missing_dep
//   Id 99 fails to resolve in the CLI; a dependency on a missing uuid is
//   accepted upstream too (test_dependency_modify_with_cold_pending_cache).

// upstream: dependencies.test.py::TestDependencies::test_add_dep_to_missing_task
#[test]
#[ignore = "FAIL: the error text is `Not found: Task `...` not found`; upstream reports \"No tasks specified.\""]
fn tw_test_add_dep_to_missing_task() {
    let (mut ctx, one, _) = setup();
    // `99 modify dep:1`
    let err = modify_dep(&mut ctx, MISSING, &[&one], &[])
        .expect_err("99 modify dep:1 must fail")
        .to_string();
    assert!(err.contains("No tasks specified."), "got: {err}");
}

// upstream: dependencies.test.py::TestDependencies::test_double_dep
//
// The second modify succeeds; its "already depends" notice is CLI feedback.
#[test]
fn tw_test_double_dep() {
    let (mut ctx, one, two) = setup();
    modify_dep(&mut ctx, &two, &[&one], &[]).expect("2 modify dep:1");
    modify_dep(&mut ctx, &two, &[&one], &[]).expect("2 modify dep:1 again");
    assert_eq!(ctx.get(&two).core.depends, vec![one]);
}

// upstream: dependencies.test.py::TestDependencies::test_circular_1
#[test]
#[ignore = "FAIL: a self-dependency is accepted; upstream fails with \"A task cannot be dependent on itself.\""]
fn tw_test_circular_1() {
    let (mut ctx, one, _) = setup();
    let err = modify_dep(&mut ctx, &one, &[&one], &[])
        .expect_err("1 modify dep:1 must fail")
        .to_string();
    assert!(
        err.contains("A task cannot be dependent on itself."),
        "got: {err}"
    );
}

// upstream: dependencies.test.py::TestDependencies::test_circular_2
#[test]
#[ignore = "FAIL: circular dependencies are accepted; upstream fails with \"Circular dependency detected and disallowed.\""]
fn tw_test_circular_2() {
    let (mut ctx, one, two) = setup();
    modify_dep(&mut ctx, &two, &[&one], &[]).expect("2 modify dep:1");
    let err = modify_dep(&mut ctx, &one, &[&two], &[])
        .expect_err("1 modify dep:2 must fail")
        .to_string();
    assert!(
        err.contains("Circular dependency detected and disallowed."),
        "got: {err}"
    );
}

// upstream: dependencies.test.py::TestDependencies::test_circular_5
#[test]
#[ignore = "FAIL: circular dependencies are accepted; upstream fails with \"Circular dependency detected and disallowed.\""]
fn tw_test_circular_5() {
    let (mut ctx, one, two) = setup();
    let rest = add_n(&mut ctx, &["three", "four", "five"]);
    let (three, four, five) = (&rest[0], &rest[1], &rest[2]);
    modify_dep(&mut ctx, five, &[four], &[]).expect("5 modify dep:4");
    modify_dep(&mut ctx, four, &[three], &[]).expect("4 modify dep:3");
    modify_dep(&mut ctx, three, &[&two], &[]).expect("3 modify dep:2");
    modify_dep(&mut ctx, &two, &[&one], &[]).expect("2 modify dep:1");
    let err = modify_dep(&mut ctx, &one, &[five], &[])
        .expect_err("1 modify dep:5 must fail")
        .to_string();
    assert!(
        err.contains("Circular dependency detected and disallowed."),
        "got: {err}"
    );
}

// upstream: dependencies.test.py::TestDependencies::test_dag
#[test]
fn tw_test_dag() {
    let (mut ctx, one, two) = setup();
    let three = ctx.add("three", None, None, None, None);
    modify_dep(&mut ctx, &one, &[&two], &[]).expect("1 modify dep:2");
    modify_dep(&mut ctx, &one, &[&three], &[]).expect("1 modify dep:3");
    modify_dep(&mut ctx, &two, &[&three], &[]).expect("2 modify dep:3");
    modify_dep(&mut ctx, &one, &[&two], &[]).expect("1 modify dep:2 is not circular");
}

// upstream: dependencies.test.py::TestDependencies::test_completed_not_circular
#[test]
fn tw_test_completed_not_circular() {
    let (mut ctx, one, two) = setup();
    modify_dep(&mut ctx, &two, &[&one], &[]).expect("2 modify dep:1");
    ctx.done(&two).expect("2 done");
    // `next`, then `1 modify dep:<completed uuid>`
    modify_dep(&mut ctx, &one, &[&two], &[]).expect("1 modify dep:<uuid>");
    assert_eq!(
        export_one(&mut ctx, &one)["depends"],
        serde_json::json!([two])
    );
}

// upstream: dependencies.test.py::TestDependencies::test_circular_with_visited_sibling
#[test]
#[ignore = "FAIL: circular dependencies are accepted; upstream fails with \"Circular dependency detected and disallowed.\""]
fn tw_test_circular_with_visited_sibling() {
    let (mut ctx, _, _) = setup();
    add_n(&mut ctx, &["three", "four"]);
    let mut uuids: Vec<String> = ctx.all_tasks().into_iter().map(|t| t.core.uuid).collect();
    uuids.sort();
    let (a, b, x, root) = (&uuids[0], &uuids[1], &uuids[2], &uuids[3]);
    modify_dep(&mut ctx, a, &[root], &[]).expect("a modify dep:root");
    modify_dep(&mut ctx, x, &[a, b], &[]).expect("x modify dep:a,b");
    let err = modify_dep(&mut ctx, root, &[b, x], &[])
        .expect_err("root modify dep:b,x must fail")
        .to_string();
    assert!(
        err.contains("Circular dependency detected and disallowed."),
        "got: {err}"
    );
}

// upstream: dependencies.test.py::TestDependencies::test_dependency_modify_with_cold_pending_cache
//
// `rc.allow.empty.filter=1 rc.bulk=0 modify depends:<missing>` modifies
// every task; the library has no filter-wide modify, so each task is updated.
#[test]
fn tw_test_dependency_modify_with_cold_pending_cache() {
    let (mut ctx, one, two) = setup();
    let missing = "90000000-0000-0000-0000-000000000000".to_string();
    for uuid in [&one, &two] {
        modify_dep(&mut ctx, uuid, &[&missing], &[]).expect("modify depends:<missing>");
    }
    for task in exported(&mut ctx) {
        assert_eq!(task["depends"], serde_json::json!([missing]), "{task}");
    }
}

// upstream: dependencies.test.py::TestDependencies::test_blocked_blocking
#[test]
fn tw_test_blocked_blocking() {
    let (mut ctx, one, two) = setup();
    modify_dep(&mut ctx, &two, &[&one], &[]).expect("2 modify dep:1");
    assert!(!has_tag(&mut ctx, &one, "BLOCKED"));
    assert!(has_tag(&mut ctx, &one, "BLOCKING"));
    assert!(has_tag(&mut ctx, &two, "BLOCKED"));
    assert!(!has_tag(&mut ctx, &two, "BLOCKING"));
}

// upstream: dependencies.test.py::TestDependencies::test_modify_multiple
#[test]
fn tw_test_modify_multiple() {
    let (mut ctx, one, two) = setup();
    let rest = add_n(&mut ctx, &["three", "four", "five"]);
    let (three, four, five) = (&rest[0], &rest[1], &rest[2]);
    modify_dep(&mut ctx, &one, &[&two, three, four], &[]).expect("1 modify dep:2,3,4");
    modify_dep(&mut ctx, &one, &[five], &[four]).expect("1 modify dep:5,-4");
    assert!(has_tag(&mut ctx, three, "BLOCKING"));
    assert!(!has_tag(&mut ctx, four, "BLOCKING"));
}

// upstream: dependencies.test.py::TestDependencies::test_done_dep
#[test]
fn tw_test_done_dep() {
    let (mut ctx, one, two) = setup();
    modify_dep(&mut ctx, &one, &[&two], &[]).expect("1 modify dep:2");
    assert!(has_tag(&mut ctx, &one, "BLOCKED"));
    ctx.done(&two).expect("2 done");
    assert!(!has_tag(&mut ctx, &one, "BLOCKED"));
}

// gap: dependencies.test.py::TestDependencies::test_dependency_bulk_removal
//   `depends:` clears the dependency list; the library has no
//   clear-dependencies operation.

// upstream: dependencies.test.py::TestDependencies::test_chain_repair
//
// `2 done` answered "y" to "Would you like the dependency chain fixed?"
// makes 3 depend on 1.
#[test]
#[ignore = "FAIL: completing a task in the middle of a dependency chain does not repair the chain (3 does not come to depend on 1)"]
fn tw_test_chain_repair() {
    let (mut ctx, one, two) = setup();
    let rest = add_n(&mut ctx, &["three", "four"]);
    let (three, four) = (&rest[0], &rest[1]);
    modify_dep(&mut ctx, &two, &[&one], &[]).expect("2 modify dep:1");
    modify_dep(&mut ctx, three, &[&two], &[]).expect("3 modify dep:2");
    modify_dep(&mut ctx, four, &[three], &[]).expect("4 modify dep:3");

    // 1 <-- 2 <-- 3 <-- 4: completing 2 repairs to 1 <-- 3 <-- 4.
    ctx.done(&two).expect("2 done");
    assert!(ctx.get(three).core.depends.contains(&one), "3 depends on 1");

    // 1 <-- 3 <-- 4: completing 1 needs no repair; then `4 delete`.
    ctx.done(&one).expect("1 done");
    ctx.delete_single(four).expect("4 delete");
    assert_eq!(ctx.get(four).core.status, TaskStatus::Deleted);
}

// n/a: dependencies.test.py::TestDependencies::{test_id_range_dep,
//      test_id_uuid_dep, test_id_uuid_short_dep}
//   CLI identifier syntax (`dep:1-2`, `dep:1,<uuid>`, `dep:<short uuid>`).

// not ported: dependencies.test.py::TestBug697::test_blocking_to_recurring,
//      dependencies.test.py::TestBug1262::{test_dependency_contains_not_UUID,
//      test_dependency_contains_matches_ID}
//   Upstream marks the first two expectedFailure and skips the third.

// ==================================================================
// dependencies.test.py :: TestBug1262
// ==================================================================

// upstream: dependencies.test.py::TestBug1262::test_dependency_contains_not_matches_other
#[test]
fn tw_test_dependency_contains_not_matches_other() {
    let mut ctx = TestContext::new();
    // setUpClass: `add "Buy oranges"`, `add "Buy apples"`,
    // `add dep:1,2 "Make fruit salad!"`
    let deps = add_n(&mut ctx, &["Buy oranges", "Buy apples"]);
    let salad = ctx.add("Make fruit salad!", None, None, None, None);
    modify_dep(&mut ctx, &salad, &[&deps[0], &deps[1]], &[]).expect("dep:1,2");

    // `list dep.contains:<c>` matches nothing for every non-hex letter.
    for c in ('a'..='z')
        .chain('A'..='Z')
        .filter(|c| !c.is_ascii_hexdigit())
    {
        let listed = ctx
            .state
            .query_tasks(Query {
                filter: TaskFilter {
                    status: Some(TaskStatus::Pending),
                    project: None,
                    tags: vec![],
                    search_term: Some(format!("dep.contains:{c}")),
                },
                sort: SortSpec::default(),
                pagination: Pagination {
                    offset: 0,
                    limit: 100,
                },
            })
            .expect("list")
            .tasks;
        assert!(listed.is_empty(), "dep.contains:{c} matched {listed:?}");
    }
}

// n/a: dependencies.test.py::TestFeature725::test_unbocked_feedback
//   The "Unblocked" feedback lines of `done` and `delete`.

// ==================================================================
// dependencies.test.py :: Test1481
// ==================================================================

/// setUp: `add parent`, `add child`, `add child2`.
fn setup_1481() -> (TestContext, String, String, String) {
    let mut ctx = TestContext::new();
    let ids = add_n(&mut ctx, &["parent", "child", "child2"]);
    (ctx, ids[0].clone(), ids[1].clone(), ids[2].clone())
}

// upstream: dependencies.test.py::Test1481::test_set_dependency_on_first_completed_task
#[test]
fn tw_test_set_dependency_on_first_completed_task() {
    let (mut ctx, parent, child1, _) = setup_1481();
    ctx.done(&child1).expect("2 done");
    modify_dep(&mut ctx, &parent, &[&child1], &[]).expect("1 modify depends:<child1>");
}

// upstream: dependencies.test.py::Test1481::test_set_dependency_on_second_completed_task
#[test]
fn tw_test_set_dependency_on_second_completed_task() {
    let (mut ctx, parent, child1, child2) = setup_1481();
    ctx.done(&child1).expect("2 done");
    ctx.done(&child2).expect("3 done");
    modify_dep(&mut ctx, &parent, &[&child2], &[]).expect("1 modify depends:<child2>");
}

// upstream: dependencies.test.py::Test1481::test_set_dependency_on_two_completed_tasks
#[test]
fn tw_test_set_dependency_on_two_completed_tasks() {
    let (mut ctx, parent, child1, child2) = setup_1481();
    ctx.done(&child1).expect("2 done");
    ctx.done(&child2).expect("3 done");
    modify_dep(&mut ctx, &parent, &[&child1, &child2], &[])
        .expect("1 modify depends:<child1>,<child2>");
}
