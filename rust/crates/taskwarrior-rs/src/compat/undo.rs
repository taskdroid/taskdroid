//! Compatibility tests translated from Taskwarrior's `undo.test.py`.
//!
//! The library exposes undo through `TaskDb::undo` (a thin wrapper over
//! taskchampion's undo points).

#[allow(unused_imports)]
use super::*;

// n/a: undo.test.py::TestUndo::test_undo_en_passant,
//      undo.test.py::TestUndoStyle::test_undo_output
//   `undo` rejecting extra arguments, and the change-log text.

// upstream: undo.test.py::TestUndo::test_add_undo
#[test]
fn tw_test_add_undo() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", None, None, None, None);
    assert_eq!(ctx.get(&uuid).core.status, TaskStatus::Pending);

    assert!(ctx.state.undo().expect("undo"), "an undo point exists");
    assert!(
        ctx.state.get_task(uuid.clone()).is_err(),
        "undo of add removes the task"
    );
    let exported: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(true).expect("export")).expect("parse export");
    assert!(exported.is_empty(), "no task remains after undo");
}

// upstream: undo.test.py::TestUndo::test_add_done_undo
#[test]
fn tw_test_add_done_undo() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("two", None, None, None, None);
    ctx.done(&uuid).expect("done");
    assert_eq!(ctx.get(&uuid).core.status, TaskStatus::Completed);

    assert!(ctx.state.undo().expect("undo"));
    assert_eq!(
        ctx.get(&uuid).core.status,
        TaskStatus::Pending,
        "undo of done restores pending"
    );
}

// upstream: undo.test.py::TestUndo::test_modify_multiple_tasks
#[test]
#[ignore = "FAIL: TaskDb has no multi-task modify; each update_task call commits its own undo point, so one `undo` reverts only the last of the three tag additions"]
fn tw_test_bulk_modify_undo() {
    let mut ctx = TestContext::new();
    let uuids: Vec<String> = ["one", "two", "three"]
        .iter()
        .map(|d| ctx.add(d, None, None, None, None))
        .collect();

    // `rc.bulk=0 1,2,3 modify +sometag`: one command, one undo point. The
    // library's only modify is per task.
    for uuid in &uuids {
        ctx.update(
            uuid,
            UpdateTaskParams {
                add_tags: vec!["sometag".to_string()],
                ..empty_update()
            },
        )
        .expect("modify +sometag");
    }
    for uuid in &uuids {
        assert!(
            user_tags(&ctx.get(uuid).core.tags).contains(&"sometag"),
            "tag added by modify"
        );
    }

    // `undo`: upstream's change log shows one tag removal for each task.
    assert!(ctx.state.undo().expect("undo"));
    for uuid in &uuids {
        assert!(
            user_tags(&ctx.get(uuid).core.tags).is_empty(),
            "one undo reverts all three modifications"
        );
    }
}

// upstream: undo.test.py::TestBug634::test_undo_no_confirmation
#[test]
fn tw_test_undo_no_confirmation() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("confirmation", "off");
    let uuid = ctx.add("Test", None, None, None, None);

    assert!(ctx.state.undo().expect("undo without prompt"));
    assert!(ctx.state.get_task(uuid).is_err(), "task is gone");
}
