//! urgency compatibility tests.
//!
//! Ported from Taskwarrior's `urgency.test.py`. Tasks are built through
//! `add_task` / `update_task` / `start_tasks` as upstream builds them with
//! `add`, `annotate` and `start`; `_get N.urgency` is the `urgency` that
//! `get_task` computes.

#[allow(unused_imports)]
use super::*;

use taskchampion::chrono::Local;

/// `_get <task>.urgency`
fn urgency_of(ctx: &mut TestContext, uuid: &str) -> f32 {
    ctx.get(uuid).computed.urgency
}

/// `assertIn("<n>\n", _get)`: the printed urgency is exactly `expected`.
fn assert_urgency(ctx: &mut TestContext, uuid: &str, expected: f32) {
    let got = urgency_of(ctx, uuid);
    assert!(
        (got - expected).abs() < 0.005,
        "expected urgency {expected}, got {got}"
    );
}

/// upstream `assertApproximately`: within 0.1.
fn assert_urgency_approx(ctx: &mut TestContext, uuid: &str, expected: f32) {
    let got = urgency_of(ctx, uuid);
    assert!(
        (got - expected).abs() < 0.1,
        "expected urgency ~{expected}, got {got}"
    );
}

/// `add <desc>` with the given setters applied to the create params.
fn add_with(ctx: &mut TestContext, desc: &str, f: impl FnOnce(&mut CreateTaskParams)) -> String {
    let mut params = CreateTaskParams {
        description: desc.to_string(),
        ..empty_params()
    };
    f(&mut params);
    ctx.state.add_task(params).expect("add")
}

fn annotate(ctx: &mut TestContext, uuid: &str, notes: &[&str]) {
    for note in notes {
        ctx.update(
            uuid,
            UpdateTaskParams {
                add_annotation: Some(note.to_string()),
                ..empty_update()
            },
        )
        .expect("annotate");
    }
}

fn add_tagged(ctx: &mut TestContext, desc: &str, tag: &str) -> std::result::Result<String, String> {
    ctx.state
        .add_task(CreateTaskParams {
            description: desc.to_string(),
            tags: vec![tag.to_string()],
            ..empty_params()
        })
        .map_err(|e| e.to_string())
}

fn hours(h: i64) -> String {
    (Utc::now() + Duration::hours(h)).to_rfc3339()
}

/// TestUrgency::setUpClass. Returns the context and the uuids, where
/// `ids[n]` is upstream's task `n` (index 0 unused).
fn urgency_fixture() -> (TestContext, Vec<String>, Option<String>) {
    let mut ctx = TestContext::new();
    let tag_err: Option<String>;
    for (key, value) in [
        ("urgency.uda.priority.H.coefficient", "10"),
        ("urgency.uda.priority.M.coefficient", "6.5"),
        ("urgency.uda.priority.L.coefficient", "3"),
        ("urgency.active.coefficient", "10"),
        ("urgency.project.coefficient", "10"),
        ("urgency.due.coefficient", "10"),
        ("urgency.blocking.coefficient", "10"),
        ("urgency.blocked.coefficient", "10"),
        ("urgency.annotations.coefficient", "10"),
        ("urgency.tags.coefficient", "10"),
        ("urgency.waiting.coefficient", "-10"),
        ("urgency.user.tag.next.coefficient", "10"),
        ("urgency.user.project.PROJECT.coefficient", "10"),
        ("urgency.user.tag.TAG.coefficient", "10"),
        ("confirmation", "0"),
    ] {
        ctx.state.config.set(key, value);
    }

    let mut ids = vec![String::new()];
    let tags = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    ids.push(ctx.add("control", None, None, None, None)); // 1
    for (desc, pri) in [("1a", "H"), ("1b", "M"), ("1c", "L")] {
        ids.push(add_with(&mut ctx, desc, |p| p.priority = Some(pri.into()))); // 2-4
    }
    ids.push(add_with(&mut ctx, "2a", |p| p.project = Some("P".into()))); // 5
    ids.push(ctx.add("3a", None, None, None, None)); // 6
    ctx.state
        .start_tasks(vec![ids[6].clone()])
        .expect("6 start");
    ids.push(add_with(&mut ctx, "4a", |p| p.tags = tags(&["next"]))); // 7
    ids.push(add_with(&mut ctx, "5a", |p| p.tags = tags(&["one"]))); // 8
    ids.push(add_with(&mut ctx, "5b", |p| p.tags = tags(&["one", "two"]))); // 9
    ids.push(add_with(&mut ctx, "5c", |p| {
        p.tags = tags(&["one", "two", "three"])
    })); // 10
    ids.push(add_with(&mut ctx, "5d", |p| {
        p.tags = tags(&["one", "two", "three", "four"])
    })); // 11
    for (desc, notes) in [
        ("6a", &["A"][..]),
        ("6b", &["A", "B"][..]),
        ("6c", &["A", "B", "C"][..]),
        ("6d", &["A", "B", "C", "D"][..]),
    ] {
        let uuid = ctx.add(desc, None, None, None, None); // 12-15
        annotate(&mut ctx, &uuid, notes);
        ids.push(uuid);
    }
    ids.push(add_with(&mut ctx, "7a", |p| {
        p.wait = Some((Utc::now() + Duration::days(3650)).to_rfc3339())
    })); // 16
    ids.push(ctx.add("8a", None, None, None, None)); // 17
    let b8 = ctx.add("8b", None, None, None, None); // 18: `depends:17`
    ctx.update(
        &b8,
        UpdateTaskParams {
            add_depends: vec![ids[17].clone()],
            ..empty_update()
        },
    )
    .expect("depends:17");
    ids.push(b8);
    for (desc, h) in [
        ("9a", -240),
        ("9b", -168),
        ("9c", -144),
        ("9d", -120),
        ("9e", -96),
        ("9f", -72),
        ("9g", -48),
        ("9h", -24),
        ("9i", 0),
        ("9j", 25),
        ("9k", 49),
        ("9l", 73),
        ("9m", 97),
        ("9n", 121),
        ("9o", 145),
        ("9p", 169),
        ("9q", 193),
        ("9r", 217),
        ("9s", 241),
        ("9t", 265),
        ("9u", 289),
        ("9v", 313),
        ("9w", 337),
        ("9x", 361),
    ] {
        ids.push(add_with(&mut ctx, desc, |p| p.due = Some(hours(h)))); // 19-42
    }
    ids.push(add_with(&mut ctx, "10a", |p| {
        p.project = Some("PROJECT".into())
    })); // 43
    // 44: `add 11a +TAG`. The library rejects upper-case user tags; the error
    // is kept so only test_urgency_user_tag fails on it.
    let tag_task = add_tagged(&mut ctx, "11a", "TAG");
    ids.push(tag_task.clone().unwrap_or_default());
    tag_err = tag_task.err();
    ids.push(add_with(&mut ctx, "12a", |p| {
        p.scheduled = Some(hours(30 * 24))
    })); // 45
    let yesterday = (Local::now().date_naive() - Duration::days(1))
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_local_timezone(Local)
        .single()
        .expect("unambiguous")
        .to_rfc3339();
    ids.push(add_with(&mut ctx, "12b", |p| p.scheduled = Some(yesterday))); // 46
    ids.push(add_with(&mut ctx, "13", |p| p.priority = Some("H".into()))); // 47
    assert_eq!(ids.len(), 48);
    (ctx, ids, tag_err)
}

// ==================================================================
// urgency.test.py :: TestUrgency
// ==================================================================

// upstream: urgency.test.py::TestUrgency::test_urgency_priority
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags (PENDING, UNBLOCKED), so a task with no tags gets 0.9 x urgency.tags.coefficient (control: 9, not 0)"]
fn tw_test_urgency_priority() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[1], 0.0);
    assert_urgency(&mut ctx, &ids[2], 10.0);
    assert_urgency(&mut ctx, &ids[3], 6.5);
    assert_urgency(&mut ctx, &ids[4], 3.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_project
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, adding 9 (project task: 19, not 10)"]
fn tw_test_urgency_project() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[5], 10.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_active
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags; PENDING, UNBLOCKED and ACTIVE add the full coefficient (20, not 10)"]
fn tw_test_urgency_active() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[6], 10.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_next
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, so +next scores the full tags coefficient (20, not 18)"]
fn tw_test_urgency_next() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[7], 18.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_tags
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, so one and two user tags score the full coefficient (10, not 8 and 9)"]
fn tw_test_urgency_tags() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[8], 8.0);
    assert_urgency(&mut ctx, &ids[9], 9.0);
    assert_urgency(&mut ctx, &ids[10], 10.0);
    assert_urgency(&mut ctx, &ids[11], 10.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_annotations
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, adding 9 (one annotation: 17, not 8); same-second annotations also collapse into one"]
fn tw_test_urgency_annotations() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[12], 8.0);
    assert_urgency(&mut ctx, &ids[13], 9.0);
    assert_urgency(&mut ctx, &ids[14], 10.0);
    assert_urgency(&mut ctx, &ids[15], 10.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_waiting
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, adding 10 (PENDING, UNBLOCKED, WAITING: 0, not -10)"]
fn tw_test_urgency_waiting() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[16], -10.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_dependencies
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags; PENDING, UNBLOCKED and BLOCKING add the full coefficient (blocking task: 20, not 10)"]
fn tw_test_urgency_dependencies() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[17], 10.0);
    assert_urgency(&mut ctx, &ids[18], 10.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_due
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags (PENDING, UNBLOCKED), adding 9 (due:-10d: 19, not 10)"]
fn tw_test_urgency_due() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[19], 10.0);
    assert_urgency(&mut ctx, &ids[20], 10.0);
    for (id, expected) in [
        (21, 9.62),
        (22, 9.24),
        (23, 8.86),
        (24, 8.48),
        (25, 8.1),
        (26, 7.71),
        (27, 7.33),
        (28, 6.94),
        (29, 6.56),
        (30, 6.17),
        (31, 5.79),
        (32, 5.41),
        (33, 5.03),
        (34, 4.65),
        (35, 4.27),
        (36, 3.89),
        (37, 3.51),
        (38, 3.13),
        (39, 2.75),
        (40, 2.37),
        (41, 2.0),
        (42, 2.0),
    ] {
        assert_urgency_approx(&mut ctx, &ids[id], expected);
    }
}

// upstream: urgency.test.py::TestUrgency::test_urgency_user_project
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, adding 9 (29, not 20)"]
fn tw_test_urgency_user_project() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[43], 20.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_user_tag
#[test]
#[ignore = "FAIL: `add 11a +TAG` is rejected: upper-case tag names are reserved for synthetic tags (`invalid tag \"TAG\"`)"]
fn tw_test_urgency_user_tag() {
    let (mut ctx, ids, tag_err) = urgency_fixture();
    assert_eq!(tag_err, None, "add 11a +TAG");
    assert_urgency(&mut ctx, &ids[44], 18.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_scheduled
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, adding 9 (scheduled:30d: 9, not 0)"]
fn tw_test_urgency_scheduled() {
    let (mut ctx, ids, _) = urgency_fixture();
    assert_urgency(&mut ctx, &ids[45], 0.0);
    assert_urgency(&mut ctx, &ids[46], 5.0);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_coefficient_override
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, adding 9 (9.01234, not 0.01234)"]
fn tw_test_urgency_coefficient_override() {
    let (mut ctx, ids, _) = urgency_fixture();
    // `rc.urgency.uda.priority.H.coefficient:0.01234 _get 47.urgency`
    ctx.state
        .config
        .set("urgency.uda.priority.H.coefficient", "0.01234");
    assert_urgency_approx(&mut ctx, &ids[47], 0.01234);
}

// upstream: urgency.test.py::TestUrgency::test_urgency_no_task
//
// `999 _urgency` fails with no output; the library's lookup of a missing
// task is an error.
#[test]
fn tw_test_urgency_no_task() {
    let (mut ctx, _, _) = urgency_fixture();
    assert!(
        ctx.state
            .get_task("00000000-0000-0000-0000-000000000999".into())
            .is_err()
    );
}

// n/a: urgency.test.py::TestUrgency::test_urgency_all_tasks
//   The `_urgency` helper command's "task N urgency" listing.

// upstream: urgency.test.py::TestUrgency::test_urgency_uuid
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags, so the control task's urgency is 9, not 0"]
fn tw_test_urgency_uuid() {
    let (mut ctx, ids, _) = urgency_fixture();
    // `<uuid> _urgency`: "task 1 urgency 0"
    assert_urgency(&mut ctx, &ids[1], 0.0);
}

// ==================================================================
// urgency.test.py :: TestUdaUrgencyForBuiltinAttribute
// ==================================================================

// upstream: urgency.test.py::TestUdaUrgencyForBuiltinAttribute::test_uda_urgency_ignored_for_tags
#[test]
fn tw_test_uda_urgency_ignored_for_tags() {
    let mut ctx = TestContext::new();
    let uuid = add_with(&mut ctx, "one", |p| p.tags = vec!["foo".into()]);
    let baseline = urgency_of(&mut ctx, &uuid);

    // `rc.urgency.uda.tags.foo.coefficient:10 _get 1.urgency`
    ctx.state
        .config
        .set("urgency.uda.tags.foo.coefficient", "10");
    assert_eq!(urgency_of(&mut ctx, &uuid), baseline);
}

// ==================================================================
// urgency.test.py :: TestBug837
// ==================================================================

// upstream: urgency.test.py::TestBug837::test_unblocked_urgency
#[test]
#[ignore = "FAIL: the tags term counts synthetic tags (PENDING, UNBLOCKED, BLOCKING), adding 1 (blocking task: 9, not 8)"]
fn tw_test_bug_837_unblocked_urgency() {
    let mut ctx = TestContext::new();
    // `add one`, `add two dep:1`, `list`
    let one = ctx.add("one", None, None, None, None);
    let two = ctx.add("two", None, None, None, None);
    ctx.update(
        &two,
        UpdateTaskParams {
            add_depends: vec![one.clone()],
            ..empty_update()
        },
    )
    .expect("dep:1");
    assert_urgency(&mut ctx, &one, 8.0);
    assert_urgency(&mut ctx, &two, -5.0);

    // `1 done`, `list`: "two" is now task 1 and unblocked.
    ctx.done(&one).expect("1 done");
    assert_urgency(&mut ctx, &two, 0.0);
}
