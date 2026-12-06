//! task_ops compatibility tests.

#[allow(unused_imports)]
use super::*;

// ==================================================================
// TestTags (TW: tag.test.py)
//
// Tag lifecycle: add on create, remove on modify, add+remove same tag
// is a net no-op, removing a missing tag is a no-op. Upstream splits
// the comma-separated `_get N.tags` output and compares sorted sets;
// `user_tags` filters virtual tags and sorts. Every step and exact
// expected set from upstream `test_tag_manipulation` is preserved.
// ==================================================================
// upstream: tag.test.py::TestTags::test_tag_manipulation
#[test]
fn tw_test_tag_manipulation() {
    let mut ctx = TestContext::new();

    // Create task with three tags. Upstream `add +one This +two is a
    // test +three` parses `+tag` tokens out of the CLI line; at the
    // library API tags are passed explicitly. Description "This is a
    // test"; tags {one, two, three}. Output checked as sorted set.
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "This is a test".into(),
            tags: vec!["one".into(), "two".into(), "three".into()],
            ..empty_params()
        })
        .expect("add");

    let task = ctx.get(&uuid);
    assert_eq!(task.core.description, "This is a test", "description");
    assert_eq!(
        user_tags(&task.core.tags),
        vec!["one", "three", "two"],
        "tags on create (sorted set one/two/three)"
    );

    // Remove tags: `1 modify -three -two -one`. Exact empty set.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            remove_tags: vec!["three".into(), "two".into(), "one".into()],
            ..empty_update()
        },
    )
    .expect("remove tags");
    let task = ctx.get(&uuid);
    assert!(
        user_tags(&task.core.tags).is_empty(),
        "tags after removal (empty set)"
    );

    // Add tags: `1 modify +four +five +six`. Exact set {four, five, six}.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_tags: vec!["four".into(), "five".into(), "six".into()],
            ..empty_update()
        },
    )
    .expect("add tags");
    let task = ctx.get(&uuid);
    assert_eq!(
        user_tags(&task.core.tags),
        vec!["five", "four", "six"],
        "tags after re-add (sorted set four/five/six)"
    );

    // Remove tags: `1 modify -four -five -six`. Exact empty set.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            remove_tags: vec!["four".into(), "five".into(), "six".into()],
            ..empty_update()
        },
    )
    .expect("remove tags");
    let task = ctx.get(&uuid);
    assert!(
        user_tags(&task.core.tags).is_empty(),
        "tags after removing four/five/six (empty set)"
    );

    // Add and remove same tag in one operation — net no-op. `1 modify
    // +duplicate -duplicate`. Exact empty set.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_tags: vec!["duplicate".into()],
            remove_tags: vec!["duplicate".into()],
            ..empty_update()
        },
    )
    .expect("add+remove same tag");
    let task = ctx.get(&uuid);
    assert!(
        user_tags(&task.core.tags).is_empty(),
        "add+remove same tag is net no-op (empty set)"
    );

    // Remove missing tag — TW reports "Modified 0 tasks" and leaves
    // the task unchanged. `1 modify -missing`. No error; exact set
    // unchanged (still empty).
    ctx.update(
        &uuid,
        UpdateTaskParams {
            remove_tags: vec!["missing".into()],
            ..empty_update()
        },
    )
    .expect("removing a missing tag must be a no-op, not an error");
    let task = ctx.get(&uuid);
    assert!(
        !user_tags(&task.core.tags).contains(&"missing"),
        "removing a missing tag must not add it"
    );
    assert!(
        user_tags(&task.core.tags).is_empty(),
        "removing a missing tag must leave the tag set intact (empty set)"
    );
}

// gap: tag.test.py::TestBug1700::test_tags_overwrite
//   `tags:tag2,tag3` replaces the tag set; the library has no replace-tags
//   operation.
// gap: tag.test.py::TestTags::test_tag_bulk_removal
//   `tags:` clears the tag set; the library has no clear-tags operation.

// n/a: modify.test.py::TestBug1306::test_mod_before_add
//   `project:PROJ add foo` is CLI argument reordering (a filter before
//   `add` becomes a modification); add_task receives the parsed params.

// ==================================================================
// TestBug1763 (TW: modify.test.py :: TestBug1763)
//
// Clearing `due:` on a task that has no due date is a no-op.
// TW reports "Modified 0 tasks" and does not bump `modified`.
// ==================================================================
// upstream: modify.test.py::TestBug1763::test_mod_nop
#[test]
#[ignore = "FAIL: update_task always bumps `modified` (db.rs set_modified), even when no field changes; TW reports \"Modified 0 tasks\""]
fn tw_test_mod_nop() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);

    let before = ctx.get(&uuid);

    // Timestamps have one-second resolution. Without this pause the add and
    // the update can land in the same second, and a spurious `modified` bump
    // would go unnoticed. The pause makes the outcome deterministic; it does
    // not paper over anything.
    std::thread::sleep(std::time::Duration::from_millis(1100));

    // Clear due on a task that never had a due date. `1 modify due:`.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            due: Some("".into()),
            ..empty_update()
        },
    )
    .expect("update must not error");

    let after = ctx.get(&uuid);

    // No modification: nothing changed, `modified` timestamp
    // unchanged. Upstream output "Modified 0 tasks."
    assert_eq!(
        after.core.modified, before.core.modified,
        "clearing a due date that was never set must not bump `modified` (TW: Modified 0 tasks)"
    );
    assert_eq!(
        format!("{:?}", after.core),
        format!("{:?}", before.core),
        "no field may change when clearing a due date that was never set"
    );
}

// ==================================================================
// TestBug3584 (TW: modify.test.py :: TestBug3584)
//
// Setting an end date on a pending task should be rejected.
// `UpdateTaskParams` has no `end` field, and `end` is a reserved task
// property in taskchampion (`Prop::End`), so it cannot be set via
// `set_udas` either; the update is rejected and a pending task cannot
// acquire an end timestamp. Upstream's specific CLI error message is
// not reproduced (the library has its own error text), but the
// observable result — rejected + no end on a pending task — matches.
// ==================================================================
// upstream: modify.test.py::TestBug3584::test_mod_pending_task_end_date
#[test]
fn tw_test_mod_pending_task_end_date() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);

    // `1 modify end:1d`. Try to set `end`. There is no `end` field;
    // `end` is a reserved property, so this cannot set an end date.
    let result = ctx.update(
        &uuid,
        UpdateTaskParams {
            set_udas: vec![UdaPair {
                key: "end".into(),
                value: "2026-06-01T00:00:00Z".into(),
            }],
            ..empty_update()
        },
    );

    // Upstream: command rejected with an error. Library cannot
    // express it; no end timestamp may appear on a pending task.
    assert!(result.is_err(), "setting `end` on a pending task rejected");
    assert!(
        ctx.get(&uuid).core.end.is_none(),
        "a pending task must not acquire an end timestamp"
    );
}

// ==================================================================
// TestLogCommand (TW: log.test.py :: TestLogCommand)
//
// `task log <desc>` creates a completed task with an end date.
// `task log <desc> wait:...` must be rejected; `task log ... recur:`
// must be rejected.
// ==================================================================
// upstream: log.test.py::TestLogCommand::test_log
#[test]
fn tw_test_log_creates_completed_task() {
    let mut ctx = TestContext::new();

    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "This is a test".into(),
            status: TaskStatus::Completed,
            ..empty_params()
        })
        .expect("log task");

    let task = ctx.get(&uuid);
    assert_eq!(
        task.core.status,
        TaskStatus::Completed,
        "log creates completed task"
    );
    assert!(
        task.core.end.is_some(),
        "completed task should have end date"
    );
}

// upstream: log.test.py::TestLogCommand::test_log_wait
#[test]
#[ignore = "FAIL: TaskDb::add_task accepts wait: on a Completed (log) task; TW rejects 'log <desc> wait:...' with 'You cannot log waiting tasks.'"]
fn tw_test_log_rejects_wait() {
    let mut ctx = TestContext::new();

    let result = ctx.state.add_task(CreateTaskParams {
        description: "This is a test".into(),
        status: TaskStatus::Completed,
        wait: Some("2026-12-31T00:00:00Z".into()),
        ..empty_params()
    });
    assert!(
        result.is_err(),
        "log with wait: must be rejected (TW: 'Cannot specify wait for a logged task')"
    );
}

// upstream: log.test.py::TestLogCommand::test_log_recur
#[test]
#[ignore = "FAIL: TaskDb::add_task forces status Recurring when a recurrence rule is present, even for a Completed (log) task; TW rejects 'log ... recur:...' with 'You cannot log recurring tasks.'"]
fn tw_test_log_rejects_recur() {
    let mut ctx = TestContext::new();

    // `log This is a test due:eom recur:weekly`. `due` is required
    // for a recurring task in the library; use a future date.
    let result = ctx.state.add_task(CreateTaskParams {
        description: "This is a test".into(),
        status: TaskStatus::Completed,
        due: Some(ctx.due_rfc(30)),
        recurrence: Some("weekly".into()),
        ..empty_params()
    });
    assert!(
        result.is_err(),
        "log with recur: must be rejected (TW: 'You cannot log recurring tasks.')"
    );
}

// ==================================================================
// TestBug1575 (TW: log.test.py :: TestBug1575)
//
// 1575: no spurious whitespace inserted into a URL.
// `log testing123 https://foo.example.com` keeps the URL intact and
// creates a completed task. tw-1575: `task log` mangles URLs when
// quoted.
// ==================================================================
// upstream: log.test.py::TestBug1575::test_spurious_whitespace_in_url
#[test]
fn tw_test_log_spurious_whitespace_in_url() {
    let mut ctx = TestContext::new();

    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "testing123 https://foo.example.com".into(),
            status: TaskStatus::Completed,
            ..empty_params()
        })
        .expect("log task");

    let task = ctx.get(&uuid);
    assert_eq!(task.core.status, TaskStatus::Completed, "log completed");
    assert_eq!(
        task.core.description, "testing123 https://foo.example.com",
        "bug 1575: no spurious whitespace inserted into URL"
    );
}

// ==================================================================
// TestAdd (TW: add.test.py)
//
// Description preservation on add. The crate API receives the
// description after CLI lexing, so these tests assert that whatever
// the parser hands over round-trips unchanged through
// add_task/get_task, plus the state of a freshly added task.
// ==================================================================
// upstream: add.test.py::TestAdd::test_add
#[test]
fn tw_test_add() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("This is a test", None, None, None, None);

    let task = ctx.get(&uuid);
    assert_eq!(
        task.core.description, "This is a test",
        "description preserved on add"
    );

    // State of a newly added task: pending, entry stamped, nothing else.
    assert_eq!(task.core.status, TaskStatus::Pending, "new task is pending");
    assert!(!task.core.entry.is_empty(), "entry timestamp set");
    assert!(!task.core.modified.is_empty(), "modified timestamp set");
    assert!(task.core.due.is_none(), "no due date");
    assert!(task.core.end.is_none(), "no end date");
    assert!(task.core.start.is_none(), "not started");
    assert!(!task.computed.is_active, "not active");
    assert!(
        user_tags(&task.core.tags).is_empty(),
        "no tags on a fresh add"
    );
    assert!(task.core.annotations.is_empty(), "no annotations");
    assert!(task.core.project.is_none(), "no project");
    assert!(task.core.priority.is_none(), "no priority");
    assert!(task.core.recurrence.is_none(), "no recurrence");
}

// ==================================================================
// TestAdd::test_floating_point_preservation (TW: add.test.py)
//
// Bug 924: '1.0' must not become '1.0000' anywhere in the pipeline.
// Exact match required: `1.0` survives exactly. Upstream
// `add \"release 3.0\"` passes escaped quotes to the CLI which the
// lexer strips; at the library API we hand over the post-lexer string
// `release 3.0`, whose 3.0 must also survive exactly.
// ==================================================================
// upstream: add.test.py::TestAdd::test_floating_point_preservation
#[test]
fn tw_test_add_floating_point_preservation() {
    let mut ctx = TestContext::new();

    let one = ctx.add("release 1.0", None, None, None, None);
    let two = ctx.add("release 2.0", None, None, None, None);
    // `add 'release 2.0'` shell-quoted -> argv `release 2.0`.
    // `add \"release 3.0\"` shell-unescaped + CLI-lexer-stripped ->
    // `release 3.0`. No CLI lexer at the library API; pass post-lexer.
    let three = ctx.add("release 3.0", None, None, None, None);

    // Exact match — `1.0` survives exactly, no zero-extension, no
    // quote retention. No `contains`, no `3.0000`.
    assert_eq!(
        ctx.get(&one).core.description,
        "release 1.0",
        "bug 924: float unmolested, exact"
    );
    assert_eq!(
        ctx.get(&two).core.description,
        "release 2.0",
        "bug 924: quoted float unmolested, exact"
    );
    assert_eq!(
        ctx.get(&three).core.description,
        "release 3.0",
        "bug 924: escaped-quote float preserved exactly, no `3.0000`"
    );
}

// ==================================================================
// TestAdd::test_escaped_quotes_are_preserved (TW: add.test.py)
//
// Bug 917: escaping runs amok — quotes inside the description stay.
// ==================================================================
// upstream: add.test.py::TestAdd::test_escaped_quotes_are_preserved
#[test]
fn tw_test_add_escaped_quotes_preserved() {
    let mut ctx = TestContext::new();

    let one = ctx.add("one 'two' three", None, None, None, None);
    let two = ctx.add("four \"five\" six", None, None, None, None);

    assert_eq!(
        ctx.get(&one).core.description,
        "one 'two' three",
        "bug 917: single quotes preserved"
    );
    assert_eq!(
        ctx.get(&two).core.description,
        "four \"five\" six",
        "bug 917: double quotes preserved"
    );
}

// ==================================================================
// TestAdd::test_extra_space_in_path (TW: add.test.py)
//
// Bug 884: path-like descriptions keep their slashes and spacing.
// ==================================================================
// upstream: add.test.py::TestAdd::test_extra_space_in_path
#[test]
fn tw_test_add_path_preserved() {
    let mut ctx = TestContext::new();

    let one = ctx.add("/one/two/three/", None, None, None, None);
    let two = ctx.add("/four/five/six/", None, None, None, None);

    assert_eq!(
        ctx.get(&one).core.description,
        "/one/two/three/",
        "bug 884: path preserved"
    );
    assert_eq!(
        ctx.get(&two).core.description,
        "/four/five/six/",
        "bug 884: quoted path preserved"
    );
}

// ==================================================================
// TestAdd::test_parentheses_and_spaces_preserved (TW: add.test.py)
//
// Bug 819: apostrophes, parentheses and spacing survive `task add`.
// ==================================================================
// upstream: add.test.py::TestAdd::test_parentheses_and_spaces_preserved
#[test]
fn tw_test_add_parentheses_preserved() {
    let mut ctx = TestContext::new();

    let one = ctx.add("foo's bar", None, None, None, None);
    let two = ctx.add("foo (bar)", None, None, None, None);
    let three = ctx.add("baz (qux)", None, None, None, None);

    assert_eq!(
        ctx.get(&one).core.description,
        "foo's bar",
        "bug 819: apostrophe preserved"
    );
    assert_eq!(
        ctx.get(&two).core.description,
        "foo (bar)",
        "bug 819: parentheses preserved"
    );
    assert_eq!(
        ctx.get(&three).core.description,
        "baz (qux)",
        "bug 819: quoted parentheses preserved"
    );
}

// ==================================================================
// TestAdd::test_single_quote_preserved (TW: add.test.py)
//
// TW-1642: a single quote inside a terminated multi-word string stays.
// `add -- "Return Randy's stuff"`. `--` is a CLI parser stop; the
// library receives the post-lexer string `Return Randy's stuff`.
// ==================================================================
// upstream: add.test.py::TestAdd::test_single_quote_preserved
#[test]
fn tw_test_add_single_quote_preserved() {
    let mut ctx = TestContext::new();

    let uuid = ctx.add("Return Randy's stuff", None, None, None, None);
    assert_eq!(
        ctx.get(&uuid).core.description,
        "Return Randy's stuff",
        "TW-1642: apostrophe preserved"
    );
}

// ==================================================================
// TestBug1359::test_add_hyphenated (TW: add.test.py)
//
// Bug 1359: one-two-three in a description must not trigger a
// "Malformed ID" error — the task is created and retrievable.
// ==================================================================
// upstream: add.test.py::TestBug1359::test_add_hyphenated
#[test]
fn tw_test_add_hyphenated_description() {
    let mut ctx = TestContext::new();

    let uuid = ctx.add("one-two-three.ca", None, None, None, None);
    let task = ctx.get(&uuid);
    assert_eq!(
        task.core.description, "one-two-three.ca",
        "bug 1359: hyphenated description intact"
    );
    assert_eq!(task.core.status, TaskStatus::Pending, "task created");
}

// ==================================================================
// TestBug1419::test_add_with_remove_tag (TW: add.test.py)
//
// Bug 1419: '-two' in a description is not a tag-removal modifier.
// ==================================================================
// upstream: add.test.py::TestBug1419::test_add_with_remove_tag
#[test]
fn tw_test_add_dash_not_a_tag() {
    let mut ctx = TestContext::new();

    let uuid = ctx.add("one -two", None, None, None, None);
    let task = ctx.get(&uuid);
    assert_eq!(
        task.core.description, "one -two",
        "bug 1419: '-two' kept in description"
    );
    assert!(
        user_tags(&task.core.tags).is_empty(),
        "bug 1419: '-two' not applied as a tag operation"
    );
}

// ==================================================================
// TestBug1527 (TW: add.test.py)
//
// Bug 1527: no extra spaces appear around slashes or inside URLs.
// `add First/Second http://taskwarrior.org`.
// ==================================================================
// upstream: add.test.py::TestBug1527::test_add_slash_quoted
#[test]
fn tw_test_add_slash_url_preserved() {
    let mut ctx = TestContext::new();

    let uuid = ctx.add(
        "First/Second http://taskwarrior.org",
        None,
        None,
        None,
        None,
    );

    let description = ctx.get(&uuid).core.description;
    // Upstream `_validate`: expected substring present, none of the
    // mangled variants present.
    assert_eq!(
        description, "First/Second http://taskwarrior.org",
        "bug 1527: slashes and URL spacing untouched"
    );
    assert!(description.contains("First/Second http://taskwarrior.org"));
    assert!(!description.contains("First / Second http: / / taskwarrior.org"));
    assert!(!description.contains("First / Second http://taskwarrior.org"));
    assert!(!description.contains("First/Second http: / / taskwarrior.org"));
}

// n/a: add.test.py::TestBug1527::test_add_slash_quoted_parser_stop
//   The `--` parser stop is consumed by the CLI; the description add_task
//   receives is the same as in test_add_slash_quoted.

// ==================================================================
// Test1549::test_lexer_state (TW: add.test.py)
//
// The token '1e ' must leave the lexer in a good state, so the
// description '1e x' is stored verbatim. At the library API there is
// no lexer; `add_task` must accept it and create the task.
// ==================================================================
// upstream: add.test.py::Test1549::test_lexer_state
#[test]
fn tw_test_add_numeric_exponent_description() {
    let mut ctx = TestContext::new();

    let uuid = ctx.add("1e x", None, None, None, None);
    assert_eq!(
        ctx.get(&uuid).core.description,
        "1e x",
        "TW-1549: exponent-like token does not disturb the description"
    );
    assert_eq!(
        ctx.get(&uuid).core.status,
        TaskStatus::Pending,
        "task created"
    );
}

// ==================================================================
// TestBug1612::test_spurious_whitespace (TW: add.test.py)
//
// Bug 1612: no spurious whitespace appears around symbols.
// ==================================================================
// upstream: add.test.py::TestBug1612::test_spurious_whitespace
#[test]
fn tw_test_add_no_spurious_whitespace() {
    let mut ctx = TestContext::new();

    let expected = [
        "foo-bar (http://baz.org/)",
        "spam (foo bar)",
        "- (foo bar)",
        "a - (foo bar)",
        "(bar) a / (foo bar)",
    ];
    let uuids: Vec<String> = expected
        .iter()
        .map(|desc| ctx.add(desc, None, None, None, None))
        .collect();

    for (uuid, want) in uuids.iter().zip(expected.iter()) {
        assert_eq!(
            ctx.get(uuid).core.description,
            *want,
            "bug 1612: no spurious whitespace"
        );
    }
}

// ==================================================================
// TestBug1719::test_improper_ordinals (TW: add.test.py)
//
// Bug 1719: descriptions may contain improper ordinals.
// ==================================================================
// upstream: add.test.py::TestBug1719::test_improper_ordinals
#[test]
fn tw_test_add_improper_ordinals() {
    let mut ctx = TestContext::new();

    let one = ctx.add("one 1th", None, None, None, None);
    let two = ctx.add("two 23rd", None, None, None, None);

    assert_eq!(
        ctx.get(&one).core.description,
        "one 1th",
        "bug 1719: improper ordinal preserved"
    );
    assert_eq!(
        ctx.get(&two).core.description,
        "two 23rd",
        "bug 1719: ordinal preserved"
    );
}

// n/a: add.test.py::TestAdd::test_modify_slash
//   `/from/to/` substitution is CLI modification syntax.

// ==================================================================
// TestDelete (TW: delete.test.py :: TestDelete)
//
// Verify that add/delete/undo yields a Pending task. `1 delete`
// (confirmed) then `undo`. CLI `_get N.status` id re-mapping and the
// `runError("list")` GC step are presentation; the library-level
// outcome is: task marked Deleted, `undo` restores Pending.
// ==================================================================
// upstream: delete.test.py::TestDelete::test_add_delete_undo
#[test]
fn tw_test_delete_add_delete_undo() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", None, None, None, None);

    // `1 delete` (confirmed).
    ctx.state
        .delete_task_single(uuid.clone())
        .expect("delete must not error");

    // Task still exists, status Deleted.
    let after_delete = ctx.get(&uuid);
    assert_eq!(
        after_delete.core.status,
        TaskStatus::Deleted,
        "task marked deleted"
    );

    // `undo` reverts the delete; task Pending again.
    assert!(ctx.state.undo().expect("undo"), "an undo point exists");
    let after_undo = ctx.get(&uuid);
    assert_eq!(
        after_undo.core.status,
        TaskStatus::Pending,
        "undo of delete restores pending"
    );
}

// ==================================================================
// TestDelete::test_delete_en_passant (TW: delete.test.py :: TestDelete)
//
// `1 delete project:work` — delete with en-passant modification;
// project applied, task deleted. `project:work`. "Deleted 1 task."
// output and `all` listing are CLI; library outcome is project set +
// status Deleted.
// ==================================================================
// upstream: delete.test.py::TestDelete::test_delete_en_passant
#[test]
fn tw_test_delete_en_passant() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);

    // `1 delete project:work`. En-passant project + delete in one op.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            status: Some(TaskStatus::Deleted),
            project: Some("work".into()),
            ..empty_update()
        },
    )
    .expect("delete with en-passant project");

    let task = ctx.get(&uuid);
    assert_eq!(task.core.status, TaskStatus::Deleted, "task deleted");
    assert_eq!(
        task.core.project.as_deref(),
        Some("work"),
        "en-passant project applied"
    );
}

// ==================================================================
// TestDelete::test_add_done_delete (TW: delete.test.py :: TestDelete)
//
// Verify that a completed task can be deleted. `add foo`, `1 done`,
// then `<uuid> delete`; status ends Deleted. "Completed 1 task." /
// "Deleted 1 task." output is CLI; library outcome is status
// transitions.
// ==================================================================
// upstream: delete.test.py::TestDelete::test_add_done_delete
#[test]
fn tw_test_delete_add_done_delete() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);

    // `1 done`.
    ctx.state
        .done_task_single(uuid.clone())
        .expect("done must not error");
    assert_eq!(
        ctx.get(&uuid).core.status,
        TaskStatus::Completed,
        "task completed"
    );

    // `<uuid> delete`.
    ctx.state
        .delete_task_single(uuid.clone())
        .expect("delete must not error");
    assert_eq!(
        ctx.get(&uuid).core.status,
        TaskStatus::Deleted,
        "a completed task can be deleted"
    );
}

// n/a: delete.test.py::TestDelete::{test_delete_single_prompt_loop,
//      test_delete_multiple_prompt_loop, test_delete_bulk_prompt_loop}
//   Confirmation prompts and closed-stdin loop prevention are CLI; the
//   library's delete calls do not prompt.

// gap: duplicate.test.py::TestDuplication::{test_duplication,
//      test_duplication_with_en_passant},
//      duplicate.test.py::TestDuplication2::test_duplication_recurrence
//   The library has no duplicate operation.
// n/a: duplicate.test.py::TestDuplication::{test_duplication_with_no_tasks,
//      test_duplication_showing_uuid}
//   CLI selection and feedback output.

// ==================================================================
// TestEnpassant / TestEnpassantMultiple (TW: enpassant.test.py)
//
// done/delete/start/stop combined with inline modifications (e.g.
// `1 done project:X`): the action and the mods must land together in
// one operation ("en passant"). CLI `/two/TWO/` substitution has no
// library counterpart; it is translated to the equivalent whole-string
// description replacement that produces the same upstream result.
// ==================================================================

/// Five tasks: one, two, three, four, five.
fn enpassant_setup() -> (TestContext, Vec<String>) {
    let mut ctx = TestContext::new();
    let ids = ["one", "two", "three", "four", "five"]
        .into_iter()
        .map(|desc| ctx.add(desc, None, None, None, None))
        .collect();
    (ctx, ids)
}

// upstream: enpassant.test.py::TestEnpassant::test_done
#[test]
fn tw_test_enpassant_done() {
    let (mut ctx, ids) = enpassant_setup();

    // `task 1 done oneanno`
    ctx.update(
        &ids[0],
        UpdateTaskParams {
            status: Some(TaskStatus::Completed),
            add_annotation: Some("oneanno".into()),
            ..empty_update()
        },
    )
    .expect("done with annotation");
    let task = ctx.get(&ids[0]);
    assert_eq!(task.core.status, TaskStatus::Completed, "done status");
    assert!(task.core.end.is_some(), "done sets end");
    assert_eq!(task.core.description, "one", "description untouched");
    assert!(
        task.core
            .annotations
            .iter()
            .any(|a| a.description == "oneanno"),
        "en-passant annotation added"
    );

    // `task 2 done /two/TWO/`. CLI substitution `/two/TWO/`; library
    // translation: whole-string replacement to "TWO".
    ctx.update(
        &ids[1],
        UpdateTaskParams {
            status: Some(TaskStatus::Completed),
            description: Some("TWO".into()),
            ..empty_update()
        },
    )
    .expect("done with description mod");
    let task = ctx.get(&ids[1]);
    assert_eq!(task.core.status, TaskStatus::Completed, "done status");
    assert!(task.core.end.is_some(), "done sets end");
    assert_eq!(task.core.description, "TWO", "en-passant modify");

    // `task 3 done +threetag`
    ctx.update(
        &ids[2],
        UpdateTaskParams {
            status: Some(TaskStatus::Completed),
            add_tags: vec!["threetag".into()],
            ..empty_update()
        },
    )
    .expect("done with tag mod");
    let task = ctx.get(&ids[2]);
    assert_eq!(task.core.status, TaskStatus::Completed, "done status");
    assert!(
        user_tags(&task.core.tags).contains(&"threetag"),
        "en-passant tag"
    );

    // `task 4 done pri:H`
    ctx.update(
        &ids[3],
        UpdateTaskParams {
            status: Some(TaskStatus::Completed),
            priority: Some("H".into()),
            ..empty_update()
        },
    )
    .expect("done with priority mod");
    let task = ctx.get(&ids[3]);
    assert_eq!(task.core.status, TaskStatus::Completed, "done status");
    assert_eq!(
        task.core.priority.as_deref(),
        Some("H"),
        "en-passant priority"
    );

    // `task 5 done pro:PROJ`
    ctx.update(
        &ids[4],
        UpdateTaskParams {
            status: Some(TaskStatus::Completed),
            project: Some("PROJ".into()),
            ..empty_update()
        },
    )
    .expect("done with project mod");
    let task = ctx.get(&ids[4]);
    assert_eq!(task.core.status, TaskStatus::Completed, "done status");
    assert_eq!(
        task.core.project.as_deref(),
        Some("PROJ"),
        "en-passant project"
    );
}

// upstream: enpassant.test.py::TestEnpassant::test_delete
#[test]
fn tw_test_enpassant_delete() {
    let (mut ctx, ids) = enpassant_setup();

    // `task 1 delete oneanno`
    ctx.update(
        &ids[0],
        UpdateTaskParams {
            status: Some(TaskStatus::Deleted),
            add_annotation: Some("oneanno".into()),
            ..empty_update()
        },
    )
    .expect("delete with annotation");
    let task = ctx.get(&ids[0]);
    assert_eq!(task.core.status, TaskStatus::Deleted, "delete status");
    assert!(task.core.end.is_some(), "delete sets end");
    assert!(
        task.core
            .annotations
            .iter()
            .any(|a| a.description == "oneanno"),
        "en-passant annotation added"
    );

    // `task 2 delete /two/TWO/`. CLI substitution; whole-string replace.
    ctx.update(
        &ids[1],
        UpdateTaskParams {
            status: Some(TaskStatus::Deleted),
            description: Some("TWO".into()),
            ..empty_update()
        },
    )
    .expect("delete with description mod");
    let task = ctx.get(&ids[1]);
    assert_eq!(task.core.status, TaskStatus::Deleted, "delete status");
    assert_eq!(task.core.description, "TWO", "en-passant modify");

    // `task 3 delete +threetag`
    ctx.update(
        &ids[2],
        UpdateTaskParams {
            status: Some(TaskStatus::Deleted),
            add_tags: vec!["threetag".into()],
            ..empty_update()
        },
    )
    .expect("delete with tag mod");
    let task = ctx.get(&ids[2]);
    assert_eq!(task.core.status, TaskStatus::Deleted, "delete status");
    assert!(
        user_tags(&task.core.tags).contains(&"threetag"),
        "en-passant tag"
    );

    // `task 4 delete pri:H`
    ctx.update(
        &ids[3],
        UpdateTaskParams {
            status: Some(TaskStatus::Deleted),
            priority: Some("H".into()),
            ..empty_update()
        },
    )
    .expect("delete with priority mod");
    let task = ctx.get(&ids[3]);
    assert_eq!(task.core.status, TaskStatus::Deleted, "delete status");
    assert_eq!(
        task.core.priority.as_deref(),
        Some("H"),
        "en-passant priority"
    );

    // `task 5 delete pro:PROJ`
    ctx.update(
        &ids[4],
        UpdateTaskParams {
            status: Some(TaskStatus::Deleted),
            project: Some("PROJ".into()),
            ..empty_update()
        },
    )
    .expect("delete with project mod");
    let task = ctx.get(&ids[4]);
    assert_eq!(task.core.status, TaskStatus::Deleted, "delete status");
    assert_eq!(
        task.core.project.as_deref(),
        Some("PROJ"),
        "en-passant project"
    );
}

// upstream: enpassant.test.py::TestEnpassant::test_start
#[test]
fn tw_test_enpassant_start() {
    let (mut ctx, ids) = enpassant_setup();

    // `task 1 start oneanno`
    ctx.update(
        &ids[0],
        UpdateTaskParams {
            start: Some(true),
            add_annotation: Some("oneanno".into()),
            ..empty_update()
        },
    )
    .expect("start with annotation");
    let task = ctx.get(&ids[0]);
    assert!(task.core.start.is_some(), "start timestamp set");
    assert!(task.computed.is_active, "task active");
    assert_eq!(task.core.status, TaskStatus::Pending, "still pending");
    assert!(
        task.core
            .annotations
            .iter()
            .any(|a| a.description == "oneanno"),
        "en-passant annotation added"
    );

    // `task 2 start /two/TWO/`. CLI substitution; whole-string replace.
    ctx.update(
        &ids[1],
        UpdateTaskParams {
            start: Some(true),
            description: Some("TWO".into()),
            ..empty_update()
        },
    )
    .expect("start with description mod");
    let task = ctx.get(&ids[1]);
    assert!(task.computed.is_active, "task active");
    assert_eq!(task.core.description, "TWO", "en-passant modify");

    // `task 3 start +threetag`
    ctx.update(
        &ids[2],
        UpdateTaskParams {
            start: Some(true),
            add_tags: vec!["threetag".into()],
            ..empty_update()
        },
    )
    .expect("start with tag mod");
    let task = ctx.get(&ids[2]);
    assert!(task.computed.is_active, "task active");
    assert!(
        user_tags(&task.core.tags).contains(&"threetag"),
        "en-passant tag"
    );

    // `task 4 start pri:H`
    ctx.update(
        &ids[3],
        UpdateTaskParams {
            start: Some(true),
            priority: Some("H".into()),
            ..empty_update()
        },
    )
    .expect("start with priority mod");
    let task = ctx.get(&ids[3]);
    assert!(task.computed.is_active, "task active");
    assert_eq!(
        task.core.priority.as_deref(),
        Some("H"),
        "en-passant priority"
    );

    // `task 5 start pro:PROJ`
    ctx.update(
        &ids[4],
        UpdateTaskParams {
            start: Some(true),
            project: Some("PROJ".into()),
            ..empty_update()
        },
    )
    .expect("start with project mod");
    let task = ctx.get(&ids[4]);
    assert!(task.computed.is_active, "task active");
    assert_eq!(
        task.core.project.as_deref(),
        Some("PROJ"),
        "en-passant project"
    );
}

// upstream: enpassant.test.py::TestEnpassant::test_stop
#[test]
fn tw_test_enpassant_stop() {
    let (mut ctx, ids) = enpassant_setup();

    // TW: `1-5 start` (confirmed with "all") before performing the stops.
    ctx.state
        .start_tasks(ids.clone())
        .expect("start all five tasks");
    assert_eq!(
        ctx.all_tasks()
            .iter()
            .filter(|t| t.computed.is_active)
            .count(),
        5,
        "all five tasks active before stop"
    );

    // `task 1 stop oneanno`
    ctx.update(
        &ids[0],
        UpdateTaskParams {
            start: Some(false),
            add_annotation: Some("oneanno".into()),
            ..empty_update()
        },
    )
    .expect("stop with annotation");
    let task = ctx.get(&ids[0]);
    assert!(task.core.start.is_none(), "start timestamp cleared");
    assert!(!task.computed.is_active, "task no longer active");
    assert_eq!(task.core.status, TaskStatus::Pending, "back to pending");
    assert!(
        task.core
            .annotations
            .iter()
            .any(|a| a.description == "oneanno"),
        "en-passant annotation added"
    );

    // `task 2 stop /two/TWO/`. CLI substitution; whole-string replace.
    ctx.update(
        &ids[1],
        UpdateTaskParams {
            start: Some(false),
            description: Some("TWO".into()),
            ..empty_update()
        },
    )
    .expect("stop with description mod");
    let task = ctx.get(&ids[1]);
    assert!(!task.computed.is_active, "task no longer active");
    assert_eq!(task.core.description, "TWO", "en-passant modify");

    // `task 3 stop +threetag`
    ctx.update(
        &ids[2],
        UpdateTaskParams {
            start: Some(false),
            add_tags: vec!["threetag".into()],
            ..empty_update()
        },
    )
    .expect("stop with tag mod");
    let task = ctx.get(&ids[2]);
    assert!(!task.computed.is_active, "task no longer active");
    assert!(
        user_tags(&task.core.tags).contains(&"threetag"),
        "en-passant tag"
    );

    // `task 4 stop pri:H`
    ctx.update(
        &ids[3],
        UpdateTaskParams {
            start: Some(false),
            priority: Some("H".into()),
            ..empty_update()
        },
    )
    .expect("stop with priority mod");
    let task = ctx.get(&ids[3]);
    assert!(!task.computed.is_active, "task no longer active");
    assert_eq!(
        task.core.priority.as_deref(),
        Some("H"),
        "en-passant priority"
    );

    // `task 5 stop pro:PROJ`
    ctx.update(
        &ids[4],
        UpdateTaskParams {
            start: Some(false),
            project: Some("PROJ".into()),
            ..empty_update()
        },
    )
    .expect("stop with project mod");
    let task = ctx.get(&ids[4]);
    assert!(!task.computed.is_active, "task no longer active");
    assert_eq!(
        task.core.project.as_deref(),
        Some("PROJ"),
        "en-passant project"
    );
}

// ==================================================================
// TestEnpassantMultiple::test_multiple (TW: enpassant.test.py)
//
// `1,2,3 done /foo/FOO/ pri:H +tag` — several tasks completed at
// once, each with the same inline mods applied. CLI substitution
// `/foo/FOO/` translated to per-task whole-string replacement matching
// upstream's resulting descriptions.
// ==================================================================
// upstream: enpassant.test.py::TestEnpassantMultiple::test_multiple
#[test]
fn tw_test_enpassant_multiple() {
    let mut ctx = TestContext::new();
    let one = ctx.add("foo", None, None, None, None);
    let two = ctx.add("foo bar", None, None, None, None);
    let three = ctx.add("baz foo baz", None, None, None, None);

    // `1,2,3 done /foo/FOO/ pri:H +tag`. `/foo/FOO/` replaces `foo`
    // with `FOO`; translated per-task to the upstream result.
    for (uuid, expected) in [(&one, "FOO"), (&two, "FOO bar"), (&three, "baz FOO baz")] {
        ctx.update(
            uuid,
            UpdateTaskParams {
                status: Some(TaskStatus::Completed),
                description: Some(expected.into()),
                priority: Some("H".into()),
                add_tags: vec!["tag".into()],
                ..empty_update()
            },
        )
        .expect("done with mods");
        let task = ctx.get(uuid);
        assert_eq!(task.core.status, TaskStatus::Completed, "done status");
        assert!(task.core.end.is_some(), "done sets end");
        assert_eq!(task.core.description, expected, "en-passant modify");
        assert_eq!(
            task.core.priority.as_deref(),
            Some("H"),
            "en-passant priority"
        );
        assert!(
            user_tags(&task.core.tags).contains(&"tag"),
            "en-passant tag"
        );
    }
}

// ==================================================================
// uuid.test.py :: TestUUID, TestBug954
// ==================================================================

/// TestUUID::setUp: the ten imported tasks.
fn uuid_fixture() -> TestContext {
    let mut ctx = TestContext::new();
    ctx.import(
        r#"[
        {"description":"one", "entry":"1315260230", "status":"pending", "uuid":"9deed7ca-843d-4259-b2c4-40ce73e8e4f3"},
        {"description":"two", "entry":"1315260230", "status":"pending", "uuid":"0f4c83d2-552f-4108-ae3f-ccc7959f84a3"},
        {"description":"three", "entry":"1315260230", "status":"pending", "uuid":"aa4abef1-1dc5-4a43-b6a0-7872df3094bb"},
        {"description":"four", "end":"1315260230", "entry":"1315260230", "status":"completed", "uuid":"ea3b4822-574c-464b-8025-7f7be9f3cc57"},
        {"description":"ssttaarrtt", "entry":"1315335826", "start":"1315338535", "status":"pending", "uuid":"d71d3566-7a6b-4c32-8f0b-6de75bb9397b"},
        {"description":"five", "end":"1315260230", "entry":"1315260230", "status":"completed", "uuid":"0f38b97e-3081-4e75-a1be-65ed3712ea4d"},
        {"description":"six", "end":"1315338826", "entry":"1315338726", "status":"completed", "uuid":"12345678-1234-1234-1234-123456789012"},
        {"description":"seven", "end":"1315338826", "entry":"1315338726", "status":"completed", "uuid":"abcdefab-abcd-abcd-abcd-abcdefabcdef"},
        {"description":"eenndd", "end":"1315335841", "entry":"1315335841", "start":"1315338516", "status":"completed", "uuid":"727baa6c-65b8-485e-a810-e133e3cd83dc"},
        {"description":"UUNNDDOO", "end":"1315338626", "entry":"1315338626", "status":"completed", "uuid":"c1361003-948e-43e8-85c8-15d28dc3c71c"}
        ]"#,
    )
    .expect("import -");
    ctx
}

/// `<uuid> modify <description>`
fn modify_description(ctx: &mut TestContext, uuid: &str, description: &str) {
    ctx.update(
        uuid,
        UpdateTaskParams {
            description: Some(description.into()),
            ..empty_update()
        },
    )
    .expect("modify");
}

/// `<uuid> modify status:<status>`
fn modify_status(ctx: &mut TestContext, uuid: &str, status: TaskStatus) {
    ctx.update(
        uuid,
        UpdateTaskParams {
            status: Some(status),
            ..empty_update()
        },
    )
    .expect("modify status");
}

/// Descriptions of the tasks with `status` (the `list` / `completed` reports).
fn descriptions_with(ctx: &mut TestContext, status: TaskStatus) -> Vec<String> {
    ctx.all_tasks()
        .into_iter()
        .filter(|t| t.core.status == status)
        .map(|t| t.core.description)
        .collect()
}

// upstream: uuid.test.py::TestUUID::test_uuid_modify_pending
#[test]
fn tw_test_uuid_modify_pending() {
    let mut ctx = uuid_fixture();
    modify_description(&mut ctx, "9deed7ca-843d-4259-b2c4-40ce73e8e4f3", "ONE");
    // `2 modify TWO`: task 2 is `two`.
    modify_description(&mut ctx, "0f4c83d2-552f-4108-ae3f-ccc7959f84a3", "TWO");
    let mut listed = descriptions_with(&mut ctx, TaskStatus::Pending);
    listed.sort();
    assert_eq!(listed, ["ONE", "TWO", "ssttaarrtt", "three"]);
}

// upstream: uuid.test.py::TestUUID::test_uuid_modify_completed
#[test]
fn tw_test_uuid_modify_completed() {
    let mut ctx = uuid_fixture();
    modify_description(&mut ctx, "ea3b4822-574c-464b-8025-7f7be9f3cc57", "FOUR");
    let mut completed = descriptions_with(&mut ctx, TaskStatus::Completed);
    completed.sort();
    assert_eq!(
        completed,
        ["FOUR", "UUNNDDOO", "eenndd", "five", "seven", "six"]
    );
}

// upstream: uuid.test.py::TestUUID::test_uuid_modify_status
#[test]
fn tw_test_uuid_modify_status() {
    let mut ctx = uuid_fixture();
    modify_status(
        &mut ctx,
        "c1361003-948e-43e8-85c8-15d28dc3c71c",
        TaskStatus::Pending,
    );
    assert!(descriptions_with(&mut ctx, TaskStatus::Pending).contains(&"UUNNDDOO".into()));
    assert!(!descriptions_with(&mut ctx, TaskStatus::Completed).contains(&"UUNNDDOO".into()));
}

// gap: uuid.test.py::TestUUID::{test_uuid_modify_start, test_uuid_modify_end,
//      test_uuid_modify_start_end}
//   Setting `start:`, `end:` or `entry:` to a date: UpdateTaskParams has no
//   date for start and no end or entry field.
// n/a: uuid.test.py::TestUUID::{test_numerical_short_uuid,
//      test_alpha_short_uuid}
//   Short uuid prefixes are CLI identifier resolution; the library takes
//   full uuids.

/// `<uuid> modify status:completed`, `_get <uuid>.status`, `<uuid> export`.
fn assert_completed_by_uuid(uuid: &str, description: &str) {
    let mut ctx = uuid_fixture();
    modify_status(&mut ctx, uuid, TaskStatus::Completed);
    assert_eq!(ctx.get(uuid).core.status, TaskStatus::Completed);
    let exported: serde_json::Value =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("json");
    let task = exported
        .as_array()
        .expect("array")
        .iter()
        .find(|t| t["uuid"] == uuid)
        .expect("exported by uuid");
    assert_eq!(task["description"], description);
}

// upstream: uuid.test.py::TestUUID::test_numerical_uuid
#[test]
fn tw_test_numerical_uuid() {
    assert_completed_by_uuid("12345678-1234-1234-1234-123456789012", "six");
}

// upstream: uuid.test.py::TestUUID::test_alpha_uuid
#[test]
fn tw_test_alpha_uuid() {
    assert_completed_by_uuid("abcdefab-abcd-abcd-abcd-abcdefabcdef", "seven");
}

// upstream: uuid.test.py::TestBug954::test_deletion_by_uuid
#[test]
fn tw_test_deletion_by_uuid() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);
    // `<uuid> delete`: "Deleting task 1 'foo'"
    ctx.delete_single(&uuid).expect("delete by uuid");
    assert_eq!(ctx.get(&uuid).core.status, TaskStatus::Deleted);
}

// upstream: uuid.test.py::TestBug954::test_deletion_by_missing_uuid
#[test]
#[ignore = "FAIL: deleting a uuid that matches no task returns Ok; upstream fails with \"No tasks specified.\""]
fn tw_test_deletion_by_missing_uuid() {
    let mut ctx = TestContext::new();
    ctx.add("foo", None, None, None, None);
    let err = ctx
        .delete_single("874e146d-07a2-2d2c-7808-a76e74b1a332")
        .expect_err("deleting a missing uuid must fail")
        .to_string();
    assert!(err.contains("No tasks specified."), "got: {err}");
}

// ==================================================================
// project.test.py :: TestBug555
// ==================================================================

// upstream: project.test.py::TestBug555::test_log_with_project_segfault
#[test]
fn tw_test_log_with_project() {
    let mut ctx = TestContext::new();
    // `log description project:p`: "Logged task"
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "description".into(),
            status: TaskStatus::Completed,
            project: Some("p".into()),
            ..empty_params()
        })
        .expect("log description project:p");
    let task = ctx.get(&uuid);
    assert_eq!(task.core.status, TaskStatus::Completed);
    assert_eq!(task.core.project.as_deref(), Some("p"));
}
