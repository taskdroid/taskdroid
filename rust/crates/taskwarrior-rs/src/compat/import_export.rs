//! import_export compatibility tests.
//!
//! Ported from Taskwarrior's `export.test.py`, `import.test.py` and
//! `tw-2575.test.py`.

#[allow(unused_imports)]
use super::*;

use std::str::FromStr;

// n/a: import-v2.test.py::TestImport::test_import_v2
//   Imports Taskwarrior 2.x pending.data / completed.data files; the library
//   reads TW3 JSON only.
// n/a: import.test.py::TestImport::test_import_file,
//      import.test.py::TestBug1441::test_import_filename
//   Importing from a file argument: the CLI reads the file.
// gap: import.test.py::TestImport::test_import_duplicate_uuid_in_input
//   Upstream warns that the input repeats a uuid; import_tasks has no
//   duplicate detection or warning channel.

// ==================================================================
// TestExport (TW: export.test.py)
//
// Export round-trip: add a task, export to JSON, verify fields.
// ==================================================================

/// `task add test` used by upstream TestExportCommand::setUp.
fn add_test_task(ctx: &mut TestContext) -> String {
    ctx.state
        .add_task(CreateTaskParams {
            description: "test".to_string(),
            ..empty_params()
        })
        .expect("add test task")
}

/// Find one task in a `task export` JSON array by UUID.
fn exported_task(json: &str, uuid: &str) -> serde_json::Value {
    let exported: Vec<serde_json::Value> = serde_json::from_str(json).expect("parse JSON");
    exported
        .into_iter()
        .find(|t| t["uuid"] == uuid)
        .expect("task in export")
}

/// Taskwarrior timestamp format `YYYYMMDDTHHMMSSZ`.
fn assert_tw_timestamp(value: &serde_json::Value, field: &str) {
    let raw_opt = value[field].as_str();
    assert!(
        raw_opt.is_some(),
        "{field} must be a string timestamp, got {value}"
    );
    let raw = raw_opt.expect("checked");
    let parsed = parse_iso8601(raw);
    assert!(
        parsed.is_ok(),
        "{field} must parse, got {raw}: {:?}",
        parsed.err()
    );
    let parsed = parsed.expect("checked");
    assert_eq!(
        parsed.format("%Y%m%dT%H%M%SZ").to_string(),
        raw,
        "{field} must be compact UTC `YYYYMMDDTHHMMSSZ`, got {raw}"
    );
}

// upstream: export.test.py::TestExportCommand::test_export_status
#[test]
fn tw_test_export_status() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    let json = ctx.export(false).expect("export");
    let exported = exported_task(&json, &uuid);
    assert_eq!(exported["status"].as_str(), Some("pending"));
}

// upstream: export.test.py::TestExportCommand::test_export_uuid
#[test]
fn tw_test_export_uuid() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    let json = ctx.export(false).expect("export");
    let exported = exported_task(&json, &uuid);
    let raw = exported["uuid"].as_str().expect("uuid is a string");
    // UUID_REGEXP from upstream basetest: 8-4-4-4-12 hex with optional version/variant.
    taskchampion::Uuid::from_str(raw).expect("uuid matches UUID format");
    assert_eq!(raw, uuid);
}

// upstream: export.test.py::TestExportCommand::test_export_entry
#[test]
fn tw_test_export_entry() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    let json = ctx.export(false).expect("export");
    assert_tw_timestamp(&exported_task(&json, &uuid), "entry");
}

// upstream: export.test.py::TestExportCommand::test_export_description
#[test]
fn tw_test_export_description() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    let json = ctx.export(false).expect("export");
    let exported = exported_task(&json, &uuid);
    assert_eq!(exported["description"].as_str(), Some("test"));
}

// upstream: export.test.py::TestExportCommand::test_export_start
#[test]
fn tw_test_export_start() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    // `1 start`
    ctx.state
        .start_tasks(vec![uuid.clone()])
        .expect("start task");

    let json = ctx.export(false).expect("export");
    assert_tw_timestamp(&exported_task(&json, &uuid), "start");
}

// upstream: export.test.py::TestExportCommand::test_export_end
#[test]
fn tw_test_export_end() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    // `1 start`, then `1 done +workaround`. Upstream uses `faketime +5`
    // before `done`; `end` and `start` only need to be distinct timestamps,
    // which the library assigns itself, so no clock shift is needed to
    // verify the `end` field format. (No integer-id filter `+workaround`
    // exists; we locate the task by the added `workaround` tag.)
    ctx.state.start_tasks(vec![uuid.clone()]).expect("start");
    ctx.done(&uuid).expect("done");
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_tags: vec!["workaround".to_string()],
            ..empty_update()
        },
    )
    .expect("add workaround tag");

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse JSON");
    let task = exported
        .iter()
        .find(|t| {
            t["tags"]
                .as_array()
                .map(|tags| tags.iter().any(|tag| tag == "workaround"))
                .unwrap_or(false)
        })
        .expect("+workaround task in export");
    assert_tw_timestamp(task, "end");
}

// upstream: export.test.py::TestExportCommand::test_export_due
#[test]
fn tw_test_export_due() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    // `1 modify due:today`. Upstream's `due:today` date synonym is resolved
    // by the CLI; the library takes an absolute timestamp, so we pass `now`.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            due: Some(Utc::now().to_rfc3339()),
            ..empty_update()
        },
    )
    .expect("set due");

    let json = ctx.export(false).expect("export");
    assert_tw_timestamp(&exported_task(&json, &uuid), "due");
}

// upstream: export.test.py::TestExportCommand::test_export_wait
#[test]
fn tw_test_export_wait() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    // `1 modify wait:tomorrow`. `wait:tomorrow` synonym resolved by CLI;
    // library takes an absolute timestamp (now + 1 day).
    ctx.update(
        &uuid,
        UpdateTaskParams {
            wait: Some((Utc::now() + Duration::days(1)).to_rfc3339()),
            ..empty_update()
        },
    )
    .expect("set wait");

    let json = ctx.export(false).expect("export");
    assert_tw_timestamp(&exported_task(&json, &uuid), "wait");
}

// upstream: export.test.py::TestExportCommand::test_export_modified
#[test]
fn tw_test_export_modified() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    let json = ctx.export(false).expect("export");
    assert_tw_timestamp(&exported_task(&json, &uuid), "modified");
}

// upstream: export.test.py::TestExportCommand::test_export_scheduled
#[test]
fn tw_test_export_scheduled() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    // `1 modify schedule:tomorrow`. `schedule:tomorrow` synonym resolved by
    // CLI; library takes an absolute timestamp (now + 1 day).
    ctx.update(
        &uuid,
        UpdateTaskParams {
            scheduled: Some((Utc::now() + Duration::days(1)).to_rfc3339()),
            ..empty_update()
        },
    )
    .expect("set scheduled");

    let json = ctx.export(false).expect("export");
    assert_tw_timestamp(&exported_task(&json, &uuid), "scheduled");
}

// upstream: export.test.py::TestExportCommand::test_export_recur
#[test]
fn tw_test_export_recur() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    // `1 modify recur:daily due:today`. `due:today` synonym resolved by
    // CLI; library takes an absolute timestamp.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            due: Some(Utc::now().to_rfc3339()),
            recurrence: Some("daily".to_string()),
            ..empty_update()
        },
    )
    .expect("set recur daily");

    let json = ctx.export(false).expect("export");
    let exported = exported_task(&json, &uuid);
    assert_eq!(exported["recur"].as_str(), Some("daily"));
}

// upstream: export.test.py::TestExportCommand::test_export_project
#[test]
fn tw_test_export_project() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    // `1 modify project:Home`
    ctx.update(
        &uuid,
        UpdateTaskParams {
            project: Some("Home".to_string()),
            ..empty_update()
        },
    )
    .expect("set project");

    let json = ctx.export(false).expect("export");
    assert_eq!(
        exported_task(&json, &uuid)["project"].as_str(),
        Some("Home")
    );
}

// upstream: export.test.py::TestExportCommand::test_export_priority
#[test]
fn tw_test_export_priority() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);

    // `1 modify priority:H`
    ctx.update(
        &uuid,
        UpdateTaskParams {
            priority: Some("H".to_string()),
            ..empty_update()
        },
    )
    .expect("set priority");

    let json = ctx.export(false).expect("export");
    assert_eq!(exported_task(&json, &uuid)["priority"].as_str(), Some("H"));
}

// upstream: export.test.py::TestExportCommand::test_export_depends
#[test]
fn tw_test_export_depends() {
    let mut ctx = TestContext::new();
    let uuid = add_test_task(&mut ctx);
    // `add everything depends on me task` / `add wrong, everything depends on me task`
    let dep1 = ctx.add("everything depends on me task", None, None, None, None);
    let dep2 = ctx.add(
        "wrong, everything depends on me task",
        None,
        None,
        None,
        None,
    );

    // `1 modify depends:2,3`. Upstream names integer ids 2 and 3; the
    // library references dependencies by UUID.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_depends: vec![dep1.clone(), dep2.clone()],
            ..empty_update()
        },
    )
    .expect("set depends");

    let json = ctx.export(false).expect("export");
    let deps = exported_task(&json, &uuid)["depends"]
        .as_array()
        .expect("depends is a list")
        .clone();
    assert_eq!(deps.len(), 2);
    for d in &deps {
        taskchampion::Uuid::from_str(d.as_str().expect("uuid string")).expect("UUID_REGEXP");
    }
    assert!(deps.iter().any(|d| d == &dep1));
    assert!(deps.iter().any(|d| d == &dep2));
}

// upstream: export.test.py::TestExportCommand::test_export_urgency
#[test]
fn tw_test_export_urgency() {
    let mut ctx = TestContext::new();
    let test_uuid = add_test_task(&mut ctx);
    // `add urgent task +urgent`
    ctx.state
        .add_task(CreateTaskParams {
            description: "urgent task".to_string(),
            tags: vec!["urgent".to_string()],
            ..empty_params()
        })
        .expect("add urgent task");

    // `1 export` selects the setUp `test` task; select it by UUID.
    let json = ctx.export(false).expect("export");
    let task = exported_task(&json, &test_uuid);
    // Urgency can be either integer or float.
    assert!(task["urgency"].is_number(), "urgency is numeric");
}

// upstream: export.test.py::TestExportCommand::test_export_numeric_uda
#[test]
fn tw_test_export_numeric_uda() {
    let mut ctx = TestContext::new();
    add_test_task(&mut ctx); // setUp `add test`
    ctx.state.config.set("uda.estimate.type", "numeric");
    // `add estimate:42 test numeric uda`
    ctx.state
        .add_task(CreateTaskParams {
            description: "test numeric uda".to_string(),
            udas: vec![UdaPair {
                key: "estimate".to_string(),
                value: "42".to_string(),
            }],
            ..empty_params()
        })
        .expect("add numeric uda task");

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse JSON");
    let task = exported
        .iter()
        .find(|t| t["description"] == "test numeric uda")
        .expect("task in export");
    assert!(task["estimate"].is_number(), "numeric UDA is numeric");
    assert_eq!(task["estimate"].as_f64(), Some(42.0));
}

// upstream: export.test.py::TestExportCommand::test_export_string_uda
#[test]
fn tw_test_export_string_uda() {
    let mut ctx = TestContext::new();
    add_test_task(&mut ctx); // setUp `add test`
    ctx.state.config.set("uda.estimate.type", "string");
    // `add estimate:big test string uda`
    ctx.state
        .add_task(CreateTaskParams {
            description: "test string uda".to_string(),
            udas: vec![UdaPair {
                key: "estimate".to_string(),
                value: "big".to_string(),
            }],
            ..empty_params()
        })
        .expect("add string uda task");

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse JSON");
    let task = exported
        .iter()
        .find(|t| t["description"] == "test string uda")
        .expect("task in export");
    assert_eq!(task["estimate"].as_str(), Some("big"));
}

// upstream: export.test.py::TestExportCommand::test_export_datetime_uda
#[test]
#[ignore = "FAIL: date-typed UDA values are stored verbatim; no date-synonym parsing (`eom`) and no `YYYYMMDDTHHMMSSZ` re-formatting for `uda.<name>.type=date`, so the field is dropped from export"]
fn tw_test_export_datetime_uda() {
    let mut ctx = TestContext::new();
    add_test_task(&mut ctx); // setUp `add test`
    ctx.state.config.set("uda.estimate.type", "date");
    // `add estimate:eom test date uda`
    ctx.state
        .add_task(CreateTaskParams {
            description: "test date uda".to_string(),
            udas: vec![UdaPair {
                key: "estimate".to_string(),
                value: "eom".to_string(),
            }],
            ..empty_params()
        })
        .expect("add date uda task");

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse JSON");
    let task = exported
        .iter()
        .find(|t| t["description"] == "test date uda")
        .expect("task in export");
    assert_tw_timestamp(task, "estimate");
}

// upstream: export.test.py::TestExportCommand::test_export_duration_uda
#[test]
#[ignore = "FAIL: duration-typed UDA values are stored verbatim; no duration parsing (`month` -> `P30D`) for `uda.<name>.type=duration`, and `tw_json` has no duration re-formatting"]
fn tw_test_export_duration_uda() {
    let mut ctx = TestContext::new();
    add_test_task(&mut ctx); // setUp `add test`
    ctx.state.config.set("uda.estimate.type", "duration");
    // `add estimate:month test duration uda`
    ctx.state
        .add_task(CreateTaskParams {
            description: "test duration uda".to_string(),
            udas: vec![UdaPair {
                key: "estimate".to_string(),
                value: "month".to_string(),
            }],
            ..empty_params()
        })
        .expect("add duration uda task");

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse JSON");
    let task = exported
        .iter()
        .find(|t| t["description"] == "test duration uda")
        .expect("task in export");
    assert_eq!(task["estimate"].as_str(), Some("P30D"));
}

// upstream: export.test.py::TestExportCommandLimit::test_export_obeys_limit
#[test]
#[ignore = "FAIL: export_tasks has no filter or limit parameter; upstream `limit:1 export` applies limit before exporting, so callers cannot request a single filtered result"]
fn tw_test_export_obeys_limit() {
    let mut ctx = TestContext::new();
    ctx.add("one", None, None, None, None);
    ctx.add("two", None, None, None, None);

    // Upstream `/o/ limit:1 export`. The filter (`/o/`) and `limit:1` are
    // applied by the CLI; export_tasks always returns every task.
    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse JSON");
    assert_eq!(exported.len(), 1, "export limit:1 returns one task");
    assert!(json.contains("one"), "matching task included");
    assert!(!json.contains("two"), "second task excluded");
}

// ==================================================================
// TestImport (TW: import.test.py)
//
// Taskwarrior JSON import: arrays, single objects, free-form whitespace,
// comma-separated dependencies, updates by UUID, and validation errors.
// ==================================================================
const TW_IMPORT_DATA: &str = r#"[
{"uuid":"a0000000-a000-a000-a000-a00000000000","description":"zero","project":"A","status":"pending","entry":"1234567889"},
{"uuid":"a1111111-a111-a111-a111-a11111111111","description":"one","project":"B","status":"pending","entry":"1234567889"},
{"uuid":"a2222222-a222-a222-a222-a22222222222","description":"two","status":"completed","entry":"1234524689","end":"1234524690"}
]"#;

/// upstream `assertData1`: two pending tasks + completed `two`, epoch fields.
fn assert_data1(ctx: &mut TestContext) {
    // `list`: regexes `1.+A.+zero` and `2.+B.+one` pin the working-set ids.
    let json = ctx.export(false).expect("export");
    assert_eq!(
        exported_task(&json, "a0000000-a000-a000-a000-a00000000000")["id"].as_i64(),
        Some(1),
        "zero is id 1"
    );
    assert_eq!(
        exported_task(&json, "a1111111-a111-a111-a111-a11111111111")["id"].as_i64(),
        Some(2),
        "one is id 2"
    );
    let zero = ctx.get("a0000000-a000-a000-a000-a00000000000");
    assert_eq!(zero.core.description, "zero");
    assert_eq!(zero.core.project.as_deref(), Some("A"));
    assert_eq!(zero.core.status, TaskStatus::Pending);
    assert!(
        parse_iso8601(&zero.core.entry).is_ok(),
        "epoch entry accepted"
    );

    let one = ctx.get("a1111111-a111-a111-a111-a11111111111");
    assert_eq!(one.core.description, "one");
    assert_eq!(one.core.project.as_deref(), Some("B"));
    assert_eq!(one.core.status, TaskStatus::Pending);

    let two = ctx.get("a2222222-a222-a222-a222-a22222222222");
    assert_eq!(two.core.description, "two");
    assert_eq!(two.core.status, TaskStatus::Completed);
    // upstream completed-report check: completion date 2/13/2009 (epoch 1234524690).
    let end =
        parse_iso8601(two.core.end.as_deref().expect("completed has end")).expect("end timestamp");
    assert_eq!(end.timestamp(), 1234524690);
}

/// upstream `assertData2`: `three` pending.
fn assert_data2(ctx: &mut TestContext) {
    // `list`: regex `3.+three` pins the working-set id.
    let json = ctx.export(false).expect("export");
    assert_eq!(
        exported_task(&json, "44444444-4444-4444-4444-444444444444")["id"].as_i64(),
        Some(3),
        "three is id 3"
    );
    let three = ctx.get("44444444-4444-4444-4444-444444444444");
    assert_eq!(three.core.description, "three");
    assert_eq!(three.core.status, TaskStatus::Pending);
}

// upstream: import.test.py::TestImport::test_import_stdin
#[test]
fn tw_test_import_stdin() {
    let mut ctx = TestContext::new();

    let count = ctx.import(TW_IMPORT_DATA).expect("import");
    assert_eq!(count, 3, "Imported 3 tasks");

    assert_data1(&mut ctx);
}

// upstream: import.test.py::TestImport::test_import_stdin_default
#[test]
fn tw_test_import_stdin_default() {
    let mut ctx = TestContext::new();

    // `task import` (no `-` argument) reads stdin by default; the library
    // always takes an explicit JSON string. `task import` data1.
    let count = ctx.import(TW_IMPORT_DATA).expect("import");
    assert_eq!(count, 3, "Imported 3 tasks");

    assert_data1(&mut ctx);
}

// upstream: import.test.py::TestImport::test_double_import
#[test]
#[ignore = "FAIL: tasks_to_json assigns export `id` by UUID-sorted position (tw_json.rs), not the working-set id, so data2's `three` (uuid 4444…) becomes id 1 and `zero` id 2; upstream lists zero=1, one=2, three=3"]
fn tw_test_double_import() {
    let mut ctx = TestContext::new();

    // `task import` data1, then `task import` data2 (single object).
    let first = ctx.import(TW_IMPORT_DATA).expect("import data1");
    assert_eq!(first, 3, "Imported 3 tasks");

    let data2 = r#"{"uuid":"44444444-4444-4444-4444-444444444444","description":"three","status":"pending","entry":"1234567889"}"#;
    let second = ctx.import(data2).expect("import data2");
    assert_eq!(second, 1, "Imported 1 tasks");

    assert_data1(&mut ctx);
    assert_data2(&mut ctx);
}

// upstream: import.test.py::TestImport::test_freeform_import
#[test]
fn tw_test_import_freeform() {
    let mut ctx = TestContext::new();
    // upstream data3: arbitrary whitespace/newlines around names and values.
    let payload = "\n\n{\n\"uuid\"\n:\n\t\t\"55555555-5555-5555-5555-555555555555\"\n,\n\"description\"\n:\n\"four\"\n,\n    \"status\"\n    :\n    \"pending\"\n    ,\n\"entry\"\n:\n\"1234567889\"\n}\n\n";

    assert_eq!(ctx.import(payload).expect("import"), 1);
    assert_eq!(
        ctx.get("55555555-5555-5555-5555-555555555555")
            .core
            .description,
        "four"
    );
}

// upstream: import.test.py::TestImport::test_import_python_json
#[test]
fn tw_test_import_python_json() {
    let mut ctx = TestContext::new();
    // Exact output of `json.dumps(json.loads(data1))`: Python's default JSON
    // formatting, one line with a space after every `,` and `:`.
    let payload = r#"[{"uuid": "a0000000-a000-a000-a000-a00000000000", "description": "zero", "project": "A", "status": "pending", "entry": "1234567889"}, {"uuid": "a1111111-a111-a111-a111-a11111111111", "description": "one", "project": "B", "status": "pending", "entry": "1234567889"}, {"uuid": "a2222222-a222-a222-a222-a22222222222", "description": "two", "status": "completed", "entry": "1234524689", "end": "1234524690"}]"#;

    assert_eq!(ctx.import(payload).expect("import"), 3, "Imported 3 tasks");
    assert_data1(&mut ctx);
}

// upstream: import.test.py::TestImport::test_import_no_newlines
#[test]
fn tw_test_import_no_newlines() {
    let mut ctx = TestContext::new();
    // data1.replace("\n", "") — JSON array without newlines.
    let payload: String = TW_IMPORT_DATA.chars().filter(|c| *c != '\n').collect();

    assert_eq!(ctx.import(&payload).expect("import"), 3, "Imported 3 tasks");
    assert_data1(&mut ctx);
}

// upstream: import.test.py::TestImport::test_import_newlines
#[test]
fn tw_test_import_newlines() {
    let mut ctx = TestContext::new();
    // Exact output of `json.dumps(json.loads(data1), indent=0)`: a newline
    // after every value, no indentation.
    let payload = "[\n{\n\"uuid\": \"a0000000-a000-a000-a000-a00000000000\",\n\"description\": \"zero\",\n\"project\": \"A\",\n\"status\": \"pending\",\n\"entry\": \"1234567889\"\n},\n{\n\"uuid\": \"a1111111-a111-a111-a111-a11111111111\",\n\"description\": \"one\",\n\"project\": \"B\",\n\"status\": \"pending\",\n\"entry\": \"1234567889\"\n},\n{\n\"uuid\": \"a2222222-a222-a222-a222-a22222222222\",\n\"description\": \"two\",\n\"status\": \"completed\",\n\"entry\": \"1234524689\",\n\"end\": \"1234524690\"\n}\n]";

    assert_eq!(ctx.import(payload).expect("import"), 3, "Imported 3 tasks");
    assert_data1(&mut ctx);
}

// upstream: import.test.py::TestImport::test_import_newlines_whitespace
#[test]
fn tw_test_import_newlines_whitespace() {
    let mut ctx = TestContext::new();
    // upstream `_data`: whitespace before and after names and values.
    let payload = r#"[
{ "uuid":"a0000000-a000-a000-a000-a00000000000" ,  "description"  :  "zero" ,"project":"A", "status":"pending","entry":"1234567889" } ,
{ "uuid":"a1111111-a111-a111-a111-a11111111111","description":"one","project":"B","status":"pending","entry":"1234567889"},     {"uuid":"a2222222-a222-a222-a222-a22222222222","description":"two","status":"completed","entry":"1234524689","end":"1234524690" }
]"#;

    assert_eq!(ctx.import(payload).expect("import"), 3, "Imported 3 tasks");
    assert_data1(&mut ctx);
}

// upstream: import.test.py::TestImport::test_import_update
#[test]
fn tw_test_import_update() {
    let mut ctx = TestContext::new();
    ctx.import(TW_IMPORT_DATA).expect("import");

    // `1.a1111111... delete` (input y) + `task next` GC.
    ctx.delete_single("a1111111-a111-a111-a111-a11111111111")
        .expect("delete a1111111");
    ctx.maintain();

    let mut tasks: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(true).expect("export")).expect("parse export");
    tasks.sort_by(|a, b| a["uuid"].as_str().cmp(&b["uuid"].as_str()));
    assert_eq!(tasks.len(), 3);

    // _t[0]=a0000000..., _t[1]=a1111111...(deleted), _t[2]=a2222222...(completed)
    tasks[0]["project"] = serde_json::json!("C");
    tasks[1]["status"] = serde_json::json!("pending"); // deleted -> pending
    tasks[2]["status"] = serde_json::json!("pending"); // completed -> pending

    // `"\n".join(json.dumps(t) for t in _t)` — line-per-task re-import.
    let payload = tasks
        .iter()
        .map(|t| serde_json::to_string(t).expect("serialize task"))
        .collect::<Vec<_>>()
        .join("\n");
    ctx.import(&payload).expect("re-import");

    let mut after: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(true).expect("export")).expect("parse export");
    after.sort_by(|a, b| a["uuid"].as_str().cmp(&b["uuid"].as_str()));
    assert_eq!(after.len(), 3, "no duplicates created");

    assert_eq!(after[0]["status"].as_str(), Some("pending"));
    assert_eq!(after[0]["project"].as_str(), Some("C"));
    assert_eq!(
        after[1]["status"].as_str(),
        Some("pending"),
        "deleted -> pending"
    );
    assert_eq!(
        after[2]["status"].as_str(),
        Some("pending"),
        "completed -> pending"
    );
}

// upstream: import.test.py::TestImport::test_import_old_depends
#[test]
fn tw_test_import_comma_separated_dependencies() {
    let mut ctx = TestContext::new();
    ctx.import(TW_IMPORT_DATA).expect("import");

    let payload = r#"{"uuid":"a0000000-a000-a000-a000-a00000000000","depends":"a1111111-a111-a111-a111-a11111111111,a2222222-a222-a222-a222-a22222222222","description":"zero","project":"A","status":"pending","entry":"1234567889"}"#;
    ctx.import(payload).expect("import");

    let mut depends = ctx.get("a0000000-a000-a000-a000-a00000000000").core.depends;
    depends.sort();
    assert_eq!(
        depends,
        vec![
            "a1111111-a111-a111-a111-a11111111111".to_string(),
            "a2222222-a222-a222-a222-a22222222222".to_string()
        ],
        "old-style comma-separated depends"
    );
}

// upstream: import.test.py::TestImport::test_import_new_depend
#[test]
fn tw_test_import_dependency_array() {
    let mut ctx = TestContext::new();
    ctx.import(TW_IMPORT_DATA).expect("import");

    let payload = r#"{"uuid":"a0000000-a000-a000-a000-a00000000000","depends":["a1111111-a111-a111-a111-a11111111111"],"description":"zero","project":"A","status":"pending","entry":"1234567889"}"#;
    ctx.import(payload).expect("import");

    assert_eq!(
        ctx.get("a0000000-a000-a000-a000-a00000000000").core.depends,
        vec!["a1111111-a111-a111-a111-a11111111111".to_string()]
    );
}

// upstream: import.test.py::TestImport::test_import_new_depends
#[test]
fn tw_test_import_new_depends() {
    let mut ctx = TestContext::new();
    ctx.import(TW_IMPORT_DATA).expect("import");

    let payload = r#"{"uuid":"a0000000-a000-a000-a000-a00000000000","depends":["a1111111-a111-a111-a111-a11111111111","a2222222-a222-a222-a222-a22222222222"],"description":"zero","project":"A","status":"pending","entry":"1234567889"}"#;
    ctx.import(payload).expect("import");

    let mut depends = ctx.get("a0000000-a000-a000-a000-a00000000000").core.depends;
    depends.sort();
    assert_eq!(
        depends,
        vec![
            "a1111111-a111-a111-a111-a11111111111".to_string(),
            "a2222222-a222-a222-a222-a22222222222".to_string()
        ],
        "several dependencies are an array"
    );
}

// upstream: import.test.py::TestImport::test_import_same_task_twice
#[test]
#[ignore = "FAIL: re-importing an identical task always re-sets every property and taskchampion bumps `modified` to now, so exports differ across the faketime +1s gap; upstream asserts byte-identical exports"]
fn tw_test_import_same_task_twice() {
    let mut ctx = TestContext::new();
    let payload = r#"{"uuid":"a1111111-a222-a333-a444-a55555555555","description":"data4"}"#;

    ctx.import(payload).expect("first import");
    let first = ctx.export(false).expect("export");
    // upstream `t.faketime("+1")`. The library cannot shift its clock and
    // cannot shift task timestamps here; advance real time 1.1s instead
    // (acceptable only for this upstream scenario).
    std::thread::sleep(std::time::Duration::from_millis(1100));
    ctx.import(payload).expect("second import");
    let second = ctx.export(false).expect("export");

    assert_eq!(first, second, "re-importing the same task changes nothing");
}

// upstream: import.test.py::TestImportValidate::test_import_invalid_uuid
#[test]
fn tw_test_import_invalid_uuid() {
    let mut ctx = TestContext::new();
    let result = ctx.import(r#"{"uuid":"1","description":"bad"}"#);
    let err = result.expect_err("import must fail").to_string();
    assert!(err.contains("Not a valid UUID"), "got `{err}`");
}

// upstream: import.test.py::TestImportValidate::test_import_invalid_uuid_array
#[test]
fn tw_test_import_invalid_uuid_array() {
    let mut ctx = TestContext::new();
    let result = ctx.import(r#"[{"uuid":"1","description":"bad"}]"#);
    let err = result.expect_err("import must fail").to_string();
    assert!(err.contains("Not a valid UUID"), "got `{err}`");
}

// upstream: import.test.py::TestImportValidate::test_import_invalid_uuid2
#[test]
fn tw_test_import_invalid_uuid2() {
    let mut ctx = TestContext::new();
    // UUID is the right length, but with s/-/0/.
    let result =
        ctx.import(r#"{"uuid":"a1a1a1a10a1a10a1a10a1a10a1a1a1a1a1a1","description":"bad"}"#);
    let err = result.expect_err("import must fail").to_string();
    assert!(err.contains("Not a valid UUID"), "got `{err}`");
}

// upstream: import.test.py::TestImportValidate::test_import_invalid_status
#[test]
fn tw_test_import_invalid_status() {
    let mut ctx = TestContext::new();
    let result = ctx.import(r#"{"status":"foo","description":"bad"}"#);
    let err = result.expect_err("import must fail").to_string();
    assert!(
        err.contains("The status 'foo' is not valid."),
        "got `{err}`"
    );
}

// upstream: import.test.py::TestImportValidate::test_import_empty_json
#[test]
fn tw_test_import_empty_json() {
    let mut ctx = TestContext::new();
    let result = ctx.import("{}");
    let err = result.expect_err("import must fail").to_string();
    assert!(err.contains("Cannot import an empty task."), "got `{err}`");
}

// upstream: import.test.py::TestImportValidate::test_import_malformed_annotation
#[test]
fn tw_test_import_malformed_annotation() {
    let mut ctx = TestContext::new();
    let result = ctx.import(r#"{"description":"bad","annotations":"bad"}"#);
    let err = result.expect_err("import must fail").to_string();
    assert!(
        err.contains("Annotations is malformed: \"bad\""),
        "got `{err}`"
    );
}

// ==================================================================
// TestImportWithoutISO (TW: import.test.py)
//
// `rc.date.iso=1/0` does not change import parsing; `20151018T144200`
// (compact, no timezone) parses to 2015-10-18T14:42:00 UTC.
// ==================================================================

// upstream: import.test.py::TestImportWithoutISO::test_import_with_iso_enabled
#[test]
fn tw_test_import_with_iso_enabled() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("date.iso", "1");
    let payload = r#"{"uuid":"a2a2a2a2-a2a2-a2a2-a2a2-a2a2a2a2a2a2","description":"one","entry":"20151018T144200"}"#;
    ctx.import(payload).expect("import");

    let task = ctx.get("a2a2a2a2-a2a2-a2a2-a2a2-a2a2a2a2a2a2");
    assert!(
        task.core.entry.contains("2015-10-18T14:42:00"),
        "entry parsed, got {}",
        task.core.entry
    );
    let entry = parse_iso8601(&task.core.entry).expect("entry timestamp");
    assert_eq!(
        entry.format("%Y-%m-%dT%H:%M:%S").to_string(),
        "2015-10-18T14:42:00"
    );
}

// upstream: import.test.py::TestImportWithoutISO::test_import_with_iso_disabled
#[test]
fn tw_test_import_with_iso_disabled() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("date.iso", "0");
    let payload = r#"{"uuid":"a2a2a2a2-a2a2-a2a2-a2a2-a2a2a2a2a2a2","description":"one","entry":"20151018T144200"}"#;
    ctx.import(payload).expect("import");

    let task = ctx.get("a2a2a2a2-a2a2-a2a2-a2a2-a2a2a2a2a2a2");
    assert!(
        task.core.entry.contains("2015-10-18T14:42:00"),
        "entry parsed, got {}",
        task.core.entry
    );
    let entry = parse_iso8601(&task.core.entry).expect("entry timestamp");
    assert_eq!(
        entry.format("%Y-%m-%dT%H:%M:%S").to_string(),
        "2015-10-18T14:42:00"
    );
}

// ==================================================================
// TestImportExportRoundtrip (TW: import.test.py)
//
// add -> export -> import into a FRESH db -> export, byte-identical.
// `modified` is NOT stripped.
// ==================================================================

/// upstream `_validate_data`.
fn validate_data(ctx: &mut TestContext, one: &str, two: &str) {
    let t1 = ctx.get(one);
    assert_eq!(t1.core.priority.as_deref(), Some("H"), "1.priority");
    assert_eq!(t1.core.project.as_deref(), Some("A"), "1.project");
    assert_eq!(t1.core.description, "one/1", "1.description");

    let t2 = ctx.get(two);
    assert_eq!(user_tags(&t2.core.tags), vec!["tag1", "tag2"], "2.tags");
    assert_eq!(t2.core.description, "two", "2.description");
}

// upstream: import.test.py::TestImportExportRoundtrip::test_import_export
#[test]
fn tw_test_import_export_roundtrip() {
    let mut t1 = TestContext::new();

    // `add priority:H project:A -- one/1`
    let one = t1
        .state
        .add_task(CreateTaskParams {
            description: "one/1".to_string(),
            priority: Some("H".to_string()),
            project: Some("A".to_string()),
            ..empty_params()
        })
        .expect("add one/1");
    // `add +tag1 +tag2 two`
    let two = t1
        .state
        .add_task(CreateTaskParams {
            description: "two".to_string(),
            tags: vec!["tag1".to_string(), "tag2".to_string()],
            ..empty_params()
        })
        .expect("add two");

    let out1 = t1.export(false).expect("export t1");

    // Fresh DB; `task import -`.
    let mut t2 = TestContext::new();
    let imported = t2.import(&out1).expect("import into fresh db");
    assert_eq!(imported, 2, "imported both tasks");
    let out2 = t2.export(false).expect("export t2");

    // byte-identical; `modified` is NOT stripped.
    assert_eq!(
        out1, out2,
        "export output is byte-identical after roundtrip"
    );

    validate_data(&mut t1, &one, &two);
    validate_data(&mut t2, &one, &two);
}

// ==================================================================
// TestExport (TW: tw-2575.test.py)
//
// setUp: four tasks, a `foo` report (filter project:A, sort urgency+) and
// `urgency.user.tag.home.coefficient=15`. `assertTaskEqual` compares every
// key of the actual task except entry/modified/uuid against the expected
// dict, so an extra or missing key fails. Values compare exactly.
// ==================================================================

/// upstream `setUp`: config plus `add one`, `add two project:strange`,
/// `add task1 +home project:A`, `add task2 +work project:A`.
fn tw2575_setup(ctx: &mut TestContext) {
    ctx.state.config.set("report.foo.description", "DESC");
    ctx.state.config.set("report.foo.labels", "ID,DESCRIPTION");
    ctx.state.config.set("report.foo.columns", "id,description");
    ctx.state.config.set("report.foo.sort", "urgency+");
    ctx.state.config.set("report.foo.filter", "project:A");
    ctx.state
        .config
        .set("urgency.user.tag.home.coefficient", "15");

    for (description, project, tag) in [
        ("one", None, None),
        ("two", Some("strange"), None),
        ("task1", Some("A"), Some("home")),
        ("task2", Some("A"), Some("work")),
    ] {
        ctx.state
            .add_task(CreateTaskParams {
                description: description.to_string(),
                project: project.map(str::to_string),
                tags: tag.map(|t| vec![t.to_string()]).unwrap_or_default(),
                ..empty_params()
            })
            .expect("add task");
    }
}

/// upstream `assertTaskEqual(t1, t2)`: for every key of the actual task
/// except entry/modified/uuid, `t1[k] == t2[k]` (KeyError if `k` is missing
/// from the expectation). Numbers compare as Python does (`0 == 0.0`).
fn assert_task_equal(actual: &serde_json::Value, expected: serde_json::Value) {
    let actual = actual.as_object().expect("task object");
    let expected = expected.as_object().expect("expected object");
    for (k, v) in actual {
        if ["entry", "modified", "uuid"].contains(&k.as_str()) {
            continue;
        }
        let want = expected
            .get(k)
            .unwrap_or_else(|| panic!("unexpected key `{k}` = {v} in {actual:?}"));
        let equal = match (v.as_f64(), want.as_f64()) {
            (Some(a), Some(b)) => a == b,
            _ => v == want,
        };
        assert!(equal, "key `{k}`: expected {want}, got {v}");
    }
}

fn tw2575_task(id: i64) -> serde_json::Value {
    match id {
        1 => serde_json::json!({"id": 1, "description": "one", "status": "pending", "urgency": 0}),
        2 => serde_json::json!({
            "id": 2, "description": "two", "project": "strange",
            "status": "pending", "urgency": 1
        }),
        3 => serde_json::json!({
            "id": 3, "description": "task1", "status": "pending",
            "project": "A", "tags": ["home"], "urgency": 16.8
        }),
        4 => serde_json::json!({
            "id": 4, "description": "task2", "status": "pending",
            "project": "A", "tags": ["work"], "urgency": 1.8
        }),
        _ => unreachable!(),
    }
}

// upstream: tw-2575.test.py::TestExport::test_exports
#[test]
#[ignore = "FAIL: calculate_urgency counts taskchampion synthetic tags (PENDING/UNBLOCKED) via `Task::get_tags().count()`, adding +0.9 (`urgency.tags.coefficient`); upstream counts only user tags, so `one`=0.9 not 0, `two`=1.9 not 1, `task1`=17 not 16.8, `task2`=2 not 1.8"]
fn tw_test_export_basic() {
    let mut ctx = TestContext::new();
    tw2575_setup(&mut ctx);

    // `task export`
    let out: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("parse JSON");
    assert_eq!(out.len(), 4);
    for (i, id) in [1, 2, 3, 4].into_iter().enumerate() {
        assert_task_equal(&out[i], tw2575_task(id));
    }
}

// upstream: tw-2575.test.py::TestExport::test_exports_filter
#[test]
#[ignore = "FAIL: export_tasks takes no filter, so `task one export` returns all four tasks; also the +0.9 synthetic-tag urgency baseline (see tw_test_export_basic)"]
fn tw_test_exports_filter() {
    let mut ctx = TestContext::new();
    tw2575_setup(&mut ctx);

    // `task one export`
    let out: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("parse JSON");
    assert_eq!(out.len(), 1);
    assert_task_equal(&out[0], tw2575_task(1));
}

// upstream: tw-2575.test.py::TestExport::test_exports_with_limits_and_filter
#[test]
#[ignore = "FAIL: export_tasks takes no filter or limit, so `task limit:4 export` / `task limit:1 export` return all four tasks; also the +0.9 synthetic-tag urgency baseline (see tw_test_export_basic)"]
fn tw_test_exports_with_limits_and_filter() {
    let mut ctx = TestContext::new();
    tw2575_setup(&mut ctx);

    // `task task limit:4 export`
    let out: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("parse JSON");
    assert_eq!(out.len(), 2);
    assert_task_equal(&out[0], tw2575_task(3));
    assert_task_equal(&out[1], tw2575_task(4));

    // `task task limit:1 export`
    let out: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("parse JSON");
    assert_eq!(out.len(), 1);
    assert_task_equal(&out[0], tw2575_task(3));
}

// upstream: tw-2575.test.py::TestExport::test_exports_report
#[test]
#[ignore = "FAIL: export_tasks takes no report, so `task export foo` ignores report.foo.filter (project:A) and report.foo.sort (urgency+) and returns all four tasks; also the +0.9 synthetic-tag urgency baseline (see tw_test_export_basic)"]
fn tw_test_export_report() {
    let mut ctx = TestContext::new();
    tw2575_setup(&mut ctx);

    // `task export foo`
    let out: Vec<serde_json::Value> =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("parse JSON");
    assert_eq!(out.len(), 2);
    assert_task_equal(&out[0], tw2575_task(4));
    assert_task_equal(&out[1], tw2575_task(3));
}
