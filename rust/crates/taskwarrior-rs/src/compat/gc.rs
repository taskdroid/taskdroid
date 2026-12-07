//! Compatibility tests ported from Taskwarrior's `gc.test.py`.
//!
//! The upstream assertions are about the integer `id` column of the `gctest`
//! report. The library's integer-ID surface is the `id` field of
//! `export_tasks`. Upstream's `add one/two/three` gives IDs 1, 2, 3 in
//! insertion order. The tasks are seeded with UUIDs in *descending* order so
//! that insertion order and UUID order disagree: an ID that matches upstream
//! must come from real working-set numbering, not from UUID sorting.

#[allow(unused_imports)]
use super::*;

const ONE: &str = "00000000-0000-4000-8000-000000000003";
const TWO: &str = "00000000-0000-4000-8000-000000000002";

/// `add one`, `add two`, `add three`, in that order. UUIDs descend so that
/// UUID order is the reverse of insertion order.
fn seed_gc_tasks(ctx: &mut TestContext) {
    let payload = r#"[
        {"uuid":"00000000-0000-4000-8000-000000000003","description":"one","status":"pending","entry":"20240101T000001Z"},
        {"uuid":"00000000-0000-4000-8000-000000000002","description":"two","status":"pending","entry":"20240101T000002Z"},
        {"uuid":"00000000-0000-4000-8000-000000000001","description":"three","status":"pending","entry":"20240101T000003Z"}
    ]"#;
    assert_eq!(ctx.import(payload).expect("seed tasks"), 3);
}

fn exported(ctx: &mut TestContext) -> Vec<serde_json::Value> {
    serde_json::from_str(&ctx.export(false).expect("export")).expect("parse export")
}

fn id_of(tasks: &[serde_json::Value], description: &str) -> i64 {
    tasks
        .iter()
        .find(|task| task["description"] == description)
        .unwrap_or_else(|| panic!("task {description} is in the report"))["id"]
        .as_i64()
        .expect("numeric id")
}

fn tags_of<'a>(tasks: &'a [serde_json::Value], description: &str) -> Vec<&'a str> {
    tasks
        .iter()
        .find(|task| task["description"] == description)
        .expect("task in report")["tags"]
        .as_array()
        .expect("tags array")
        .iter()
        .map(|tag| tag.as_str().expect("tag string"))
        .collect()
}

// upstream: gc.test.py::TestGC::test_gc_off_id
#[test]
#[ignore = "FAIL: tasks_to_json assigns export `id` by UUID-sorted position (tw_json.rs), not the working-set id, so `one` (inserted first, highest UUID) is exported as id 3"]
fn tw_test_gc_off_id() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("gc", "0");
    seed_gc_tasks(&mut ctx);

    let one = ONE;
    ctx.done(one).expect("1 done");

    // `gctest` still shows `1 one`: the completed task keeps its ID.
    let tasks = exported(&mut ctx);
    assert_eq!(id_of(&tasks, "one"), 1, "completed task keeps ID 1");
}

// upstream: gc.test.py::TestGC::test_gc_off_mod
#[test]
#[ignore = "FAIL: update_task rejects the all-uppercase user tag 'TWO' (taskchampion Tag reserves uppercase names for synthetic tags); also export ids are UUID-sorted positions, not working-set ids"]
fn tw_test_gc_off_mod() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("gc", "0");
    seed_gc_tasks(&mut ctx);

    let one = ONE;
    let two = TWO;
    ctx.done(one).expect("1 done");
    ctx.maintain(); // the first `gctest` report
    let modified = ctx.update(
        two,
        UpdateTaskParams {
            add_tags: vec!["TWO".to_string()],
            ..empty_update()
        },
    );
    assert!(modified.is_ok(), "2 mod +TWO must be accepted");

    // `gctest` still shows `2 two TWO`.
    let tasks = exported(&mut ctx);
    assert_eq!(id_of(&tasks, "two"), 2, "modified task keeps ID 2");
    assert!(tags_of(&tasks, "two").contains(&"TWO"), "modified 'two'");
}

// upstream: gc.test.py::TestGC::test_gc_on_id
#[test]
#[ignore = "FAIL: update_task rejects the all-uppercase user tag 'TWO' (taskchampion Tag reserves uppercase names for synthetic tags); also export ids are UUID-sorted positions over all non-deleted tasks and TaskDb ignores `gc`, so ids are never compacted"]
fn tw_test_gc_on_id() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("gc", "1");
    seed_gc_tasks(&mut ctx);

    let one = ONE;
    let two = TWO;
    ctx.done(one).expect("1 done");
    let modified = ctx.update(
        two,
        UpdateTaskParams {
            add_tags: vec!["TWO".to_string()],
            ..empty_update()
        },
    );
    assert!(modified.is_ok(), "2 mod +TWO must be accepted");
    ctx.maintain(); // the report that triggers GC

    let tasks = exported(&mut ctx);
    assert_eq!(id_of(&tasks, "two"), 1, "GC renumbers 'two' to 1");
    assert_eq!(id_of(&tasks, "three"), 2, "GC renumbers 'three' to 2");
    assert!(tags_of(&tasks, "two").contains(&"TWO"));
}
