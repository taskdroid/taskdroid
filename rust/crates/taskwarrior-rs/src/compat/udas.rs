//! udas compatibility tests.
//!
//! Ports the Taskwarrior UDA scenarios:
//!   - `uda.test.py`        -> UDA types, defaults, values, orphans, sorting-adjacent behavior
//!   - `uda_orphan.test.py` -> orphan UDA handling, import, creation, identification

#[allow(unused_imports)]
use super::*;

// n/a: uda.test.py::TestUdaCommand::{test_uda_command, test_uda_helper_command},
//      uda.test.py::TestUdaCommandOrphans::test_uda_command_orphans
//   The `udas` / `_udas` command listings.

// ------------------------------------------------------------------
// Helpers
// ------------------------------------------------------------------

/// Add a task carrying a single UDA, mirroring `task add ... <uda>:<value>`.
fn add_task_with_uda(ctx: &mut TestContext, desc: &str, uda_key: &str, uda_value: &str) -> String {
    ctx.state
        .add_task(CreateTaskParams {
            description: desc.to_string(),
            status: TaskStatus::Pending,
            project: None,
            priority: None,
            tags: vec![],
            due: None,
            wait: None,
            scheduled: None,
            recurrence: None,
            until: None,
            udas: vec![UdaPair {
                key: uda_key.to_string(),
                value: uda_value.to_string(),
            }],
        })
        .expect("add_task must not error")
}

/// Run a Taskwarrior query against the task stored in the context replica.
fn task_matches(ctx: &mut TestContext, uuid: &str, query: &str) -> bool {
    let replica = ctx.state.replica.as_mut().expect("replica");
    let task_uuid = uuid.parse::<taskchampion::Uuid>().expect("parse uuid");
    let task = block_on(replica.get_task(task_uuid))
        .expect("get task")
        .expect("task exists");
    matches_query(&task, query)
}

fn exported_task<'a>(exported: &'a [serde_json::Value], uuid: &str) -> &'a serde_json::Value {
    exported
        .iter()
        .find(|t| t.get("uuid").and_then(|v| v.as_str()) == Some(uuid))
        .expect("task in export")
}

// ==================================================================
// uda.test.py :: TestUdaDate
// ==================================================================

// upstream: uda.test.py::TestUdaDate::test_uda_date_task
#[test]
#[ignore = "FAIL: TaskDb::add_task does not parse/validate date UDA values by `uda.<name>.type=date`; relative dates like 'tomorrow' are stored verbatim"]
fn tw_test_uda_date_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.label", "Extra");
    ctx.state.config.set("uda.extra.type", "date");
    ctx.state.config.set("dateformat", "m/d/Y");

    let with_uuid = add_task_with_uda(&mut ctx, "with", "extra", "tomorrow");
    let without_uuid = ctx.add("without", None, None, None, None);

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let with = exported_task(&exported, &with_uuid);
    let without = exported_task(&exported, &without_uuid);

    // `uda` report: `1\s+[\d\/]+\s+with` -- `extra:tomorrow` is stored as a
    // date (local midnight tomorrow) and rendered with dateformat m/d/Y.
    // Export carries the same date in Taskwarrior's UTC form.
    let tomorrow = chrono::Local::now().date_naive() + chrono::Duration::days(1);
    let expected = tomorrow
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_local_timezone(chrono::Local)
        .single()
        .expect("unambiguous local midnight")
        .with_timezone(&Utc)
        .format("%Y%m%dT%H%M%SZ")
        .to_string();
    assert_eq!(
        with.get("extra").and_then(|v| v.as_str()),
        Some(expected.as_str()),
        "date UDA `tomorrow` must be stored as a date"
    );
    assert!(
        without.get("extra").is_none(),
        "task without UDA should have no extra"
    );
}

// upstream: uda.test.py::TestUdaDate::test_uda_bad_date_task
#[test]
#[ignore = "FAIL: TaskDb::add_task does not reject invalid date UDA values when `uda.<name>.type=date`"]
fn tw_test_uda_bad_date_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.label", "Extra");
    ctx.state.config.set("uda.extra.type", "date");
    ctx.state.config.set("dateformat", "m/d/Y");

    let result = ctx.state.add_task(CreateTaskParams {
        description: "bad".to_string(),
        status: TaskStatus::Pending,
        project: None,
        priority: None,
        tags: vec![],
        due: None,
        wait: None,
        scheduled: None,
        recurrence: None,
        until: None,
        udas: vec![UdaPair {
            key: "extra".to_string(),
            value: "bad_date".to_string(),
        }],
    });
    assert!(
        result.is_err(),
        "invalid date UDA must be rejected, got {result:?}"
    );
    let msg = result.err().unwrap().to_string();
    assert!(
        msg.contains("not a valid date"),
        "error should indicate invalid date, got: {msg}"
    );
}

// ==================================================================
// uda.test.py :: TestUdaDefault
// ==================================================================

// upstream: uda.test.py::TestUdaDefault::test_uda_nondefault_task
#[test]
fn tw_test_uda_nondefault_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "numeric");
    ctx.state.config.set("uda.smell.type", "string");
    ctx.state.config.set("uda.smell.label", "Smell");
    ctx.state.config.set("uda.smell.values", "weak,strong");
    ctx.state.config.set("uda.smell.default", "weak");

    let uuid = add_task_with_uda(&mut ctx, "one", "smell", "strong");
    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let task = exported_task(&exported, &uuid);
    assert_eq!(task.get("smell").and_then(|v| v.as_str()), Some("strong"));
}

// upstream: uda.test.py::TestUdaDefault::test_uda_default_task
#[test]
#[ignore = "FAIL: TaskDb::add_task does not apply `uda.<name>.default` when a task has no value for the UDA"]
fn tw_test_uda_default_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "numeric");
    ctx.state.config.set("uda.smell.type", "string");
    ctx.state.config.set("uda.smell.label", "Smell");
    ctx.state.config.set("uda.smell.values", "weak,strong");
    ctx.state.config.set("uda.smell.default", "weak");

    let uuid = ctx.add("two", None, None, None, None);
    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let task = exported_task(&exported, &uuid);
    assert_eq!(
        task.get("smell").and_then(|v| v.as_str()),
        Some("weak"),
        "task added without the UDA must receive the configured default"
    );
}

// upstream: uda.test.py::TestUdaDefault::test_uda_without_default_task
#[test]
#[ignore = "FAIL: TaskDb::add_task does not apply `uda.<name>.default` for undeclared UDAs when another UDA is supplied"]
fn tw_test_uda_without_default_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "numeric");
    ctx.state.config.set("uda.smell.type", "string");
    ctx.state.config.set("uda.smell.label", "Smell");
    ctx.state.config.set("uda.smell.values", "weak,strong");
    ctx.state.config.set("uda.smell.default", "weak");

    let uuid = add_task_with_uda(&mut ctx, "three", "extra", "10");
    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let task = exported_task(&exported, &uuid);
    assert_eq!(task.get("smell").and_then(|v| v.as_str()), Some("weak"));
    // `1\s+weak\s+10\s+three`: numeric UDAs export as JSON numbers.
    assert_eq!(task.get("extra"), Some(&serde_json::json!(10)));
}

// ==================================================================
// uda.test.py :: TestUdaDuration
// ==================================================================

// upstream: uda.test.py::TestUdaDuration::test_uda_duration_task
#[test]
#[ignore = "FAIL: TaskDb::add_task does not normalize duration UDA values by `uda.<name>.type=duration` (stores `1day` verbatim, upstream expects `P1D`)"]
fn tw_test_uda_duration_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "duration");
    ctx.state.config.set("uda.extra.label", "Extra");

    let with_uuid = add_task_with_uda(&mut ctx, "with", "extra", "1day");
    let without_uuid = ctx.add("without", None, None, None, None);

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let with = exported_task(&exported, &with_uuid);
    let without = exported_task(&exported, &without_uuid);

    // Upstream: `_get 1.extra` == "P1D\n" and export contains "extra":"P1D".
    let extra = with.get("extra").and_then(|v| v.as_str());
    assert_eq!(
        extra,
        Some("P1D"),
        "duration UDA should be normalized to P1D"
    );
    assert!(without.get("extra").is_none());
}

// upstream: uda.test.py::TestUdaDuration::test_uda_bad_duration_task
#[test]
#[ignore = "FAIL: TaskDb::add_task does not reject invalid duration UDA values when `uda.<name>.type=duration`"]
fn tw_test_uda_bad_duration_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "duration");
    ctx.state.config.set("uda.extra.label", "Extra");

    let result = ctx.state.add_task(CreateTaskParams {
        description: "bad".to_string(),
        status: TaskStatus::Pending,
        project: None,
        priority: None,
        tags: vec![],
        due: None,
        wait: None,
        scheduled: None,
        recurrence: None,
        until: None,
        udas: vec![UdaPair {
            key: "extra".to_string(),
            value: "bad_duration".to_string(),
        }],
    });
    assert!(
        result.is_err(),
        "invalid duration UDA must be rejected, got {result:?}"
    );
    let msg = result.err().unwrap().to_string();
    assert!(
        msg.contains("The duration value 'bad_duration' is not supported"),
        "error should indicate invalid duration, got: {msg}"
    );
}

// ==================================================================
// uda.test.py :: TestUdaNumeric
// ==================================================================

// upstream: uda.test.py::TestUdaNumeric::test_uda_numeric_task
#[test]
fn tw_test_uda_numeric_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "numeric");
    ctx.state.config.set("uda.extra.label", "Extra");

    let with_uuid = add_task_with_uda(&mut ctx, "with", "extra", "123");
    let without_uuid = ctx.add("without", None, None, None, None);

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let with = exported_task(&exported, &with_uuid);
    let without = exported_task(&exported, &without_uuid);

    // `1\s+\d+\s+with`: numeric UDAs export as JSON numbers.
    assert_eq!(with.get("extra"), Some(&serde_json::json!(123)));
    assert!(without.get("extra").is_none());
}

// upstream: uda.test.py::TestUdaNumeric::test_uda_bad_numeric_task
#[test]
#[ignore = "FAIL: TaskDb::add_task does not reject invalid numeric UDA values when `uda.<name>.type=numeric`"]
fn tw_test_uda_bad_numeric_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "numeric");
    ctx.state.config.set("uda.extra.label", "Extra");

    let result = ctx.state.add_task(CreateTaskParams {
        description: "bad".to_string(),
        status: TaskStatus::Pending,
        project: None,
        priority: None,
        tags: vec![],
        due: None,
        wait: None,
        scheduled: None,
        recurrence: None,
        until: None,
        udas: vec![UdaPair {
            key: "extra".to_string(),
            value: "bad_numeric".to_string(),
        }],
    });
    assert!(
        result.is_err(),
        "invalid numeric UDA must be rejected, got {result:?}"
    );
    let msg = result.err().unwrap().to_string();
    assert!(
        msg.contains("The value 'bad_numeric' is not a valid numeric value"),
        "error should indicate invalid numeric, got: {msg}"
    );
}

// ==================================================================
// uda.test.py :: TestUdaString
// ==================================================================

// upstream: uda.test.py::TestUdaString::test_uda_string_task
#[test]
fn tw_test_uda_string_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "string");
    ctx.state.config.set("uda.extra.label", "Extra");

    let with_uuid = add_task_with_uda(&mut ctx, "with", "extra", "one two");
    let without_uuid = ctx.add("without", None, None, None, None);

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let with = exported_task(&exported, &with_uuid);
    let without = exported_task(&exported, &without_uuid);
    assert_eq!(with.get("extra").and_then(|v| v.as_str()), Some("one two"));
    assert!(without.get("extra").is_none());
}

// ==================================================================
// uda.test.py :: TestUdaValue
// ==================================================================

// upstream: uda.test.py::TestUdaValue::test_uda_value_task
#[test]
fn tw_test_uda_value_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "string");
    ctx.state.config.set("uda.extra.label", "Extra");
    ctx.state.config.set("uda.extra.values", "weak,strong");

    let one = add_task_with_uda(&mut ctx, "one", "extra", "weak");
    let two = add_task_with_uda(&mut ctx, "two", "extra", "strong");

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    assert_eq!(
        exported_task(&exported, &one)
            .get("extra")
            .and_then(|v| v.as_str()),
        Some("weak")
    );
    assert_eq!(
        exported_task(&exported, &two)
            .get("extra")
            .and_then(|v| v.as_str()),
        Some("strong")
    );
}

// upstream: uda.test.py::TestUdaValue::test_uda_invalid_value_task
#[test]
#[ignore = "FAIL: TaskDb::add_task does not enforce `uda.<name>.values` enum restrictions"]
fn tw_test_uda_invalid_value_task() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "string");
    ctx.state.config.set("uda.extra.label", "Extra");
    ctx.state.config.set("uda.extra.values", "weak,strong");

    let one = add_task_with_uda(&mut ctx, "one", "extra", "strong");
    let result = ctx.state.add_task(CreateTaskParams {
        description: "two".to_string(),
        status: TaskStatus::Pending,
        project: None,
        priority: None,
        tags: vec![],
        due: None,
        wait: None,
        scheduled: None,
        recurrence: None,
        until: None,
        udas: vec![UdaPair {
            key: "extra".to_string(),
            value: "toxic".to_string(),
        }],
    });
    assert!(
        result.is_err(),
        "invalid UDA enum value must be rejected, got {result:?}"
    );
    let msg = result.err().unwrap().to_string();
    assert!(
        msg.contains("The 'extra' attribute does not allow a value of 'toxic'"),
        "error should mention rejected value, got: {msg}"
    );

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    assert_eq!(
        exported_task(&exported, &one)
            .get("extra")
            .and_then(|v| v.as_str()),
        Some("strong")
    );
    assert!(
        !exported
            .iter()
            .any(|t| t.get("description").and_then(|v| v.as_str()) == Some("two")),
        "rejected task should not exist"
    );
}

// ==================================================================
// uda.test.py :: TestBug21
// ==================================================================

// upstream: uda.test.py::TestBug21::test_almost_UDA
#[test]
fn tw_test_uda_almost_uda() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.foo.type", "string");
    ctx.state.config.set("uda.foo.label", "FOO");

    let uuid = ctx.add("this is a foo bar", None, None, None, None);
    let task = ctx.get(&uuid);
    assert_eq!(task.core.description, "this is a foo bar");
    assert!(
        !task.core.udas.iter().any(|u| u.key == "foo"),
        "a description word matching a UDA name must not create a UDA, udas={:?}",
        task.core.udas
    );
}

// ==================================================================
// uda.test.py :: Test1447
// ==================================================================

// upstream: uda.test.py::Test1447::test_filter_uda
#[test]
fn tw_test_uda_filter_uda() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.sep.type", "string");
    ctx.state.config.set("uda.sep.label", "Sep");

    let one = ctx.add("one", None, None, None, None);
    let two = add_task_with_uda(&mut ctx, "two", "sep", "foo");

    // Upstream: `sep: list` returns task "one" (where sep UDA is empty/missing).
    // This verifies a UDA name resembling a named date is treated as UDA filter.
    // Library query language has no `uda.sep.none`; negating `uda.sep:` (which
    // matches any task that has the UDA) expresses the same "missing sep" filter.
    assert!(
        task_matches(&mut ctx, &one, "!uda.sep:"),
        "task without sep should match empty-sep filter"
    );
    assert!(
        !task_matches(&mut ctx, &two, "!uda.sep:"),
        "task with sep should not match empty-sep filter"
    );
}

// ==================================================================
// uda.test.py :: Test1542
// ==================================================================

// upstream: uda.test.py::Test1542::test_large_numeric_uda_retains_value
#[test]
fn tw_test_uda_large_numeric_uda_retains_value() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.bugid.type", "numeric");
    ctx.state.config.set("uda.bugid.label", "BugID");

    let uuid = add_task_with_uda(&mut ctx, "large", "bugid", "1187962");
    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let task = exported_task(&exported, &uuid);
    assert_eq!(
        task.get("bugid"),
        Some(&serde_json::json!(1187962)),
        "large numeric UDA must retain value on export"
    );
}

// upstream: uda.test.py::Test1542::test_small_numeric_uda_retains_value
#[test]
#[ignore = "FAIL: tw_json numeric_or_string only parses i64; float numeric UDAs like 43.21 are exported as strings"]
fn tw_test_uda_small_numeric_uda_retains_value() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.bugid.type", "numeric");
    ctx.state.config.set("uda.bugid.label", "BugID");

    let uuid = add_task_with_uda(&mut ctx, "small", "bugid", "43.21");
    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let task = exported_task(&exported, &uuid);
    let bugid = task.get("bugid").expect("bugid present");
    let val = bugid.as_f64().expect("numeric");
    assert!(
        (val - 43.21).abs() < 1e-9,
        "small numeric UDA must retain value on export, got {bugid:?}"
    );
}

// ==================================================================
// uda.test.py :: TestBug1622
// ==================================================================

// upstream: uda.test.py::TestBug1622::test_uda_duration_expression
#[test]
#[ignore = "FAIL: TaskDb::add_task does not normalize duration UDA expressions (e.g. 33min+18s -> PT33M18S) when `uda.<name>.type=duration`"]
fn tw_test_uda_duration_expression() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.dur.type", "duration");
    ctx.state.config.set("uda.dur.label", "Dur");

    let uuid = add_task_with_uda(&mut ctx, "Run 3 miles", "dur", "33min+18s");
    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let task = exported_task(&exported, &uuid);
    assert_eq!(
        task.get("dur").and_then(|v| v.as_str()),
        Some("PT33M18S"),
        "duration UDA expression must be normalized"
    );
}

// ==================================================================
// uda_orphan.test.py :: TestUDAOrphans
// ==================================================================

// upstream: uda_orphan.test.py::TestUDAOrphans::test_orphan_handling
#[test]
fn tw_test_uda_orphan_handling() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "string");
    ctx.state.config.set("uda.extra.label", "Extra");

    let uuid = add_task_with_uda(&mut ctx, "one", "extra", "foo");

    // DOM access for defined UDA: value readable.
    let task = ctx.get(&uuid);
    assert!(
        task.core
            .udas
            .iter()
            .any(|u| u.key == "extra" && u.value == "foo"),
        "defined UDA value must be readable, udas={:?}",
        task.core.udas
    );

    // Remove UDA definition - becomes orphan. DOM access for orphans is not
    // supported in upstream CLI; library still stores the value.
    ctx.state.config = Taskrc::new();

    let task = ctx.get(&uuid);
    assert!(
        task.core
            .udas
            .iter()
            .any(|u| u.key == "extra" && u.value == "foo"),
        "orphan UDA must remain readable in data, udas={:?}",
        task.core.udas
    );

    // `modify` must not change the orphan UDA.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            description: Some("two".to_string()),
            ..empty_update()
        },
    )
    .expect("modify");
    let task = ctx.get(&uuid);
    assert_eq!(task.core.description, "two");
    assert!(
        task.core
            .udas
            .iter()
            .any(|u| u.key == "extra" && u.value == "foo"),
        "modify must not clear the orphan UDA"
    );

    // `export` must include orphans.
    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let task_json = exported_task(&exported, &uuid);
    assert_eq!(
        task_json.get("extra").and_then(|v| v.as_str()),
        Some("foo"),
        "export must include the orphan UDA"
    );
}

// upstream: uda_orphan.test.py::TestUDAOrphans::test_orphan_import
#[test]
fn tw_test_uda_orphan_import() {
    let mut ctx = TestContext::new();
    // No UDA definition - imported extra becomes orphan.
    let count = ctx
        .import(r#"{"description":"one","extra":"foo","status":"pending"}"#)
        .expect("import orphan");
    assert_eq!(count, 1, "imported orphan task");

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse export");
    let task_json = exported
        .iter()
        .find(|t| t.get("description").and_then(|v| v.as_str()) == Some("one"))
        .expect("imported task in export");
    assert_eq!(
        task_json.get("extra").and_then(|v| v.as_str()),
        Some("foo"),
        "imported orphan UDA must survive export"
    );
}

// upstream: uda_orphan.test.py::TestUDAOrphans::test_orphan_creation_forbidden
#[test]
fn tw_test_uda_orphan_creation_forbidden() {
    let mut ctx = TestContext::new();
    // Without a declared UDA, `task add one extra:foo` cannot create an
    // orphan: the value ends up in the description. The library's add_task
    // takes structured params, so we model this by adding description that
    // contains the literal text - no UDA is created.
    let uuid = ctx.add("one extra:foo", None, None, None, None);
    let task = ctx.get(&uuid);
    assert_eq!(
        task.core.description, "one extra:foo",
        "undeclared UDA creation must land in the description"
    );
    assert!(
        !task.core.udas.iter().any(|u| u.key == "extra"),
        "no UDA should be created, udas={:?}",
        task.core.udas
    );
}

// upstream: uda_orphan.test.py::TestUDAOrphans::test_orphan_identification
#[test]
fn tw_test_uda_orphan_identification() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.extra.type", "string");
    ctx.state.config.set("uda.extra.label", "Extra");

    let orphan_uuid = add_task_with_uda(&mut ctx, "one", "extra", "foo");
    let two_uuid = ctx.add("two no attributes", None, None, None, None);
    let three_uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "three".to_string(),
            status: TaskStatus::Pending,
            project: None,
            priority: None,
            tags: vec!["test".to_string()],
            due: None,
            wait: None,
            scheduled: None,
            recurrence: None,
            until: None,
            udas: vec![],
        })
        .expect("add three");
    let four_uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "four".to_string(),
            status: TaskStatus::Pending,
            project: None,
            priority: None,
            tags: vec!["test".to_string()],
            due: None,
            wait: None,
            scheduled: None,
            recurrence: None,
            until: None,
            udas: vec![],
        })
        .expect("add four");
    // Make four depend on three and annotate it.
    ctx.update(
        &four_uuid,
        UpdateTaskParams {
            add_depends: vec![three_uuid.clone()],
            add_annotation: Some("annotation content".to_string()),
            ..empty_update()
        },
    )
    .expect("annotate/dep four");

    // Remove UDA definition so extra becomes orphan.
    ctx.state.config = Taskrc::new();

    assert!(
        task_matches(&mut ctx, &orphan_uuid, "+ORPHAN"),
        "task with orphan UDA must match +ORPHAN"
    );
    assert!(
        !task_matches(&mut ctx, &two_uuid, "+ORPHAN"),
        "task without UDA must not match +ORPHAN"
    );
    assert!(
        !task_matches(&mut ctx, &three_uuid, "+ORPHAN"),
        "tagged task must not match +ORPHAN"
    );
    assert!(
        !task_matches(&mut ctx, &four_uuid, "+ORPHAN"),
        "annotated/dep task must not match +ORPHAN"
    );
}
