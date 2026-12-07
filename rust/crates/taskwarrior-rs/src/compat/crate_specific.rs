//! Crate-specific tests. Not ported from upstream Taskwarrior.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, QueryResult, SortField, SortSpec, TaskFilter};

fn all_filter() -> TaskFilter {
    TaskFilter {
        status: None,
        project: None,
        tags: vec![],
        search_term: None,
    }
}

fn query(
    ctx: &mut TestContext,
    filter: TaskFilter,
    sort: SortField,
    descending: bool,
    offset: usize,
    limit: usize,
) -> QueryResult {
    ctx.state
        .query_tasks(Query {
            filter,
            sort: SortSpec {
                field: sort,
                descending,
            },
            pagination: Pagination { offset, limit },
        })
        .expect("query_tasks must not error")
}

fn descriptions(result: &QueryResult) -> Vec<String> {
    result
        .tasks
        .iter()
        .map(|t| t.core.description.clone())
        .collect()
}

/// Crate-specific: equal created timestamps fall back to UUID ascending.
/// Taskwarrior's tie-breaking is not specified the same way; this pins the
/// library's current deterministic behavior.
#[test]
fn crate_test_sorting_created_tiebreaks_by_uuid() {
    let mut ctx = TestContext::new();
    let payload = r#"[
        {"uuid":"bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb","description":"b-task","status":"pending","entry":"2015-01-01T00:00:00Z"},
        {"uuid":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","description":"a-task","status":"pending","entry":"2015-01-01T00:00:00Z"}
    ]"#;
    assert_eq!(ctx.import(payload).expect("import"), 2);

    let asc = query(&mut ctx, all_filter(), SortField::Created, false, 0, 100);
    assert_eq!(
        descriptions(&asc),
        vec!["a-task", "b-task"],
        "equal created timestamps fall back to UUID ascending"
    );

    let desc = query(&mut ctx, all_filter(), SortField::Created, true, 0, 100);
    assert_eq!(
        descriptions(&desc),
        vec!["a-task", "b-task"],
        "descending created with equal timestamps keeps UUID tie-break"
    );
}

/// Crate-specific: due descending order. Upstream datesort only checks `due+`.
#[test]
fn crate_test_datesort_due_descending() {
    let mut ctx = TestContext::new();
    ctx.add("one", Some("2015-01-01T00:00:00Z"), None, None, None);
    ctx.add("two", Some("2015-02-01T00:00:00Z"), None, None, None);
    ctx.add("three", Some("2015-03-01T00:00:00Z"), None, None, None);

    let result = query(&mut ctx, all_filter(), SortField::Due, true, 0, 100);
    assert_eq!(descriptions(&result), vec!["three", "two", "one"]);
}

// The library removes an annotation by its entry timestamp.
#[test]
fn crate_test_remove_annotation_by_entry() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", None, None, None, None);
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_annotation: Some("alpha".to_string()),
            ..empty_update()
        },
    )
    .expect("annotate");
    let entry = ctx.get(&uuid).core.annotations[0].entry.clone();
    ctx.update(
        &uuid,
        UpdateTaskParams {
            remove_annotations: vec![entry],
            ..empty_update()
        },
    )
    .expect("remove by entry");
    assert!(ctx.get(&uuid).core.annotations.is_empty());
}

/// Crate-specific: sorting is applied before offset/limit slicing.
#[test]
fn crate_test_sorting_due_pagination_composes_after_sort() {
    let mut ctx = TestContext::new();
    for (desc, due) in [
        ("t1", "2026-01-01T00:00:00Z"),
        ("t2", "2026-01-02T00:00:00Z"),
        ("t3", "2026-01-03T00:00:00Z"),
        ("t4", "2026-01-04T00:00:00Z"),
        ("t5", "2026-01-05T00:00:00Z"),
    ] {
        ctx.add(desc, Some(due), None, None, None);
    }

    let page1 = query(&mut ctx, all_filter(), SortField::Due, false, 0, 2);
    assert_eq!(page1.total, 5);
    assert_eq!(descriptions(&page1), vec!["t1", "t2"]);
    assert_eq!(page1.next_offset, Some(2));

    let page2 = query(&mut ctx, all_filter(), SortField::Due, false, 2, 2);
    assert_eq!(descriptions(&page2), vec!["t3", "t4"]);
    assert_eq!(page2.next_offset, Some(4));

    let page3 = query(&mut ctx, all_filter(), SortField::Due, false, 4, 2);
    assert_eq!(descriptions(&page3), vec!["t5"]);
    assert_eq!(page3.next_offset, None);
}

/// Crate-specific: the default query order is urgency descending.
#[test]
fn crate_test_sorting_urgency_descending_is_default_query_order() {
    let mut ctx = TestContext::new();
    // Use due dates to create different urgencies with default coefficients.
    let far = ctx.add("far", Some(&ctx.due_rfc(30)), None, None, None);
    let soon = ctx.add("soon", Some(&ctx.due_rfc(1)), None, None, None);
    let none = ctx.add("none", None, None, None, None);

    let result = ctx
        .state
        .query_tasks(Query {
            filter: all_filter(),
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 100,
            },
        })
        .expect("query");
    let got = descriptions(&result);
    // Default sort is Urgency descending; due-soon should rank above far/none.
    assert_eq!(got[0], "soon", "most urgent task first: {got:?}");
    assert!(
        got.iter().position(|d| d == "soon") < got.iter().position(|d| d == "far"),
        "soon before far: {got:?}"
    );
    assert!(
        got.iter().position(|d| d == "far") < got.iter().position(|d| d == "none"),
        "far due before no due: {got:?}"
    );
    let _ = (far, soon, none);
}

// ==================================================================
// Import and export (crate-specific)
// ==================================================================

/// Crate-specific: Taskwarrior's import replaces the stored task with the
/// imported one; properties missing from the payload are cleared, not kept.
/// Only `entry` survives when omitted.
#[test]
fn crate_test_import_update_clears_omitted_fields() {
    let mut ctx = TestContext::new();
    let uuid = "b0000000-b000-b000-b000-b00000000000";
    let seed = r#"[{
        "uuid":"b0000000-b000-b000-b000-b00000000000",
        "description":"original",
        "status":"pending",
        "entry":"20240101T000000Z",
        "project":"Old",
        "priority":"H",
        "tags":["alpha","beta"],
        "due":"20270101T000000Z",
        "wait":"20260101T000000Z",
        "scheduled":"20260201T000000Z",
        "until":"20271231T000000Z",
        "start":"20260115T000000Z",
        "end":"20260101T000000Z",
        "foo":"bar",
        "annotations":[{"entry":"20240110T000000Z","description":"note"}],
        "depends":["b1111111-b111-b111-b111-b11111111111"]
    }]"#;
    ctx.import(seed).expect("seed import");

    let update = r#"[{"uuid":"b0000000-b000-b000-b000-b00000000000","description":"updated"}]"#;
    ctx.import(update).expect("update import");

    let task = ctx.get(uuid);
    assert_eq!(task.core.description, "updated");
    assert_eq!(task.core.project, None, "omitted project must be cleared");
    assert_eq!(task.core.priority, None, "omitted priority must be cleared");
    assert!(
        user_tags(&task.core.tags).is_empty(),
        "omitted tags must be cleared"
    );
    assert!(
        task.core.depends.is_empty(),
        "omitted depends must be cleared"
    );
    assert!(
        task.core.annotations.is_empty(),
        "omitted annotations must be cleared"
    );
    assert_eq!(task.core.due, None, "omitted due must be cleared");
    assert_eq!(task.core.wait, None, "omitted wait must be cleared");
    assert_eq!(
        task.core.scheduled, None,
        "omitted scheduled must be cleared"
    );
    assert_eq!(task.core.until, None, "omitted until must be cleared");
    assert_eq!(task.core.start, None, "omitted start must be cleared");
    assert_eq!(task.core.end, None, "omitted end must be cleared");
    assert!(
        task.core.udas.iter().all(|uda| uda.key != "foo"),
        "omitted UDAs must be cleared"
    );
    assert!(
        parse_iso8601(&task.core.entry).is_ok(),
        "entry is preserved when omitted"
    );

    // Values that are supplied replace the old ones instead of being merged.
    let replace = r#"[{
        "uuid":"b0000000-b000-b000-b000-b00000000000",
        "description":"replaced",
        "project":"New",
        "priority":"L",
        "tags":["gamma"],
        "foo":"baz",
        "annotations":[{"entry":"20240111T000000Z","description":"note2"}],
        "depends":["b2222222-b222-b222-b222-b22222222222"]
    }]"#;
    ctx.import(replace).expect("replace import");

    let task = ctx.get(uuid);
    assert_eq!(task.core.project.as_deref(), Some("New"));
    assert_eq!(task.core.priority.as_deref(), Some("L"));
    assert_eq!(user_tags(&task.core.tags), vec!["gamma"]);
    assert_eq!(
        task.core.depends,
        vec!["b2222222-b222-b222-b222-b22222222222".to_string()]
    );
    assert_eq!(task.core.annotations.len(), 1);
    assert_eq!(task.core.annotations[0].description, "note2");
    assert!(
        task.core
            .udas
            .iter()
            .any(|uda| uda.key == "foo" && uda.value == "baz")
    );
}

/// Crate-specific: Taskwarrior generates an `end` date for completed/deleted
/// tasks, so an omitted `end` is taken from the existing task instead of being
/// cleared.
#[test]
fn crate_test_import_update_preserves_generated_end() {
    let mut ctx = TestContext::new();
    let uuid = "c0000000-c000-c000-c000-c00000000000";
    ctx.import(&format!(
        r#"[{{"uuid":"{uuid}","description":"done","status":"completed","entry":"20240301T000000Z","end":"20250101T000000Z"}}]"#
    ))
    .expect("seed import");

    ctx.import(&format!(
        r#"[{{"uuid":"{uuid}","description":"done again","status":"completed"}}]"#
    ))
    .expect("update import");

    let task = ctx.get(uuid);
    let end = parse_iso8601(task.core.end.as_deref().expect("end preserved")).expect("end date");
    assert_eq!(end.to_rfc3339(), "2025-01-01T00:00:00+00:00");
}

/// Crate-specific: export emits flat Taskwarrior JSON (no `TaskSnapshot`
/// `core`/`computed` wrapper); `id` and `urgency` are derived.
#[test]
fn crate_test_export_is_taskwarrior_flat_json() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("test", None, None, None, None);

    let json = ctx.export(false).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse JSON");
    let exported = exported
        .iter()
        .find(|t| t["uuid"] == uuid)
        .expect("task in export");

    assert!(exported.get("core").is_none(), "no TaskSnapshot wrapper");
    assert!(
        exported.get("computed").is_none(),
        "no TaskSnapshot wrapper"
    );
    assert!(exported["id"].is_number(), "id is derived");
    assert!(exported["urgency"].is_number(), "urgency is derived");
    assert_eq!(exported["uuid"].as_str(), Some(uuid.as_str()));
}

/// Crate-specific: Taskwarrior 2 wrote one JSON object per line; `task
/// import` still reads that format as a fallback.
#[test]
fn crate_test_import_line_by_line() {
    let mut ctx = TestContext::new();
    let payload = concat!(
        "{\"uuid\":\"66666666-6666-6666-6666-666666666666\",\"description\":\"six\",\"status\":\"pending\",\"entry\":\"1234567889\"}\n",
        "{\"uuid\":\"77777777-7777-7777-7777-777777777777\",\"description\":\"seven\",\"status\":\"pending\",\"entry\":\"1234567889\"}\n",
    );

    assert_eq!(ctx.import(payload).expect("import"), 2);
    assert_eq!(
        ctx.get("66666666-6666-6666-6666-666666666666")
            .core
            .description,
        "six"
    );
    assert_eq!(
        ctx.get("77777777-7777-7777-7777-777777777777")
            .core
            .description,
        "seven"
    );
}

/// TW3 JSON with epoch-seconds `entry`/`end` values (the shape produced by
/// `task export`): two pending and two resolved tasks.
#[test]
fn crate_test_import_epoch_entry_timestamps() {
    let mut ctx = TestContext::new();

    let payload1 = r#"[
        {"uuid":"ad7f7585-bff3-4b57-a116-abfc9f71ee4a","description":"bing","status":"pending","entry":"1734397061"},
        {"uuid":"591ccfee-dd8d-44e9-908a-40618257cf54","description":"baz","status":"pending","entry":"1734397063"}
    ]"#;
    assert_eq!(ctx.import(payload1).expect("import pending"), 2);

    let payload2 = r#"[
        {"uuid":"6849568f-55d7-4152-8db0-00356e39f0bb","description":"foo","status":"deleted","entry":"1734397054","end":"1734397073"},
        {"uuid":"51921813-7abb-412d-8ada-7c1417d01209","description":"bar","status":"completed","entry":"1734397056","end":"1734397065"}
    ]"#;
    assert_eq!(ctx.import(payload2).expect("import resolved"), 2);

    let json = ctx.export(true).expect("export");
    let exported: Vec<serde_json::Value> = serde_json::from_str(&json).expect("parse JSON");
    let pending = exported.iter().filter(|t| t["status"] == "pending").count();
    let completed = exported
        .iter()
        .filter(|t| t["status"] == "completed")
        .count();
    let deleted = exported.iter().filter(|t| t["status"] == "deleted").count();
    assert_eq!((pending, completed, deleted), (2, 1, 1));
}

// ==================================================================
// Config-key recognition (crate-specific)
//
// Key recognition in `Taskrc::validate` beyond the upstream `show` cases.
// ==================================================================

#[test]
fn crate_test_config_unrecognized_key_warns() {
    let issues = Taskrc::validate("imnotrecognized=kai\n");
    assert_eq!(issues.len(), 1, "only the unknown key must be reported");
    assert!(
        issues[0]
            .message
            .contains("unrecognized config key `imnotrecognized`"),
        "unexpected issue: {}",
        issues[0].message
    );
}

#[test]
fn crate_test_config_alias_key_recognized() {
    let issues = Taskrc::validate("alias.xyzzyx=status:waiting\n");
    assert!(
        issues.is_empty(),
        "alias overrides must be recognized Taskwarrior keys: {:?}",
        issues
    );
}

#[test]
fn crate_test_config_uda_keys_are_recognized() {
    let issues = Taskrc::validate(
        "uda.smell.type=string\nuda.smell.label=Smell\nuda.smell.values=weak,strong\nuda.smell.default=weak\n",
    );
    assert!(
        issues.is_empty(),
        "UDA config keys must be recognized: {:?}",
        issues
    );

    let mut config = Taskrc::new();
    config.set("uda.smell.type", "string");
    config.set("uda.smell.label", "Smell");
    config.set("uda.smell.values", "weak,strong");
    config.set("uda.smell.default", "weak");
    assert_eq!(config.get("uda.smell.type"), Some("string"));
    assert_eq!(config.get("uda.smell.label"), Some("Smell"));
    assert_eq!(config.get("uda.smell.values"), Some("weak,strong"));
    assert_eq!(config.get("uda.smell.default"), Some("weak"));
}

#[test]
#[ignore = "FAIL: Taskrc::validate does not validate `uda.<name>.type` values (string/numeric/date/duration); any value is accepted as an untyped known key"]
fn crate_test_config_invalid_uda_type_rejected() {
    let issues = Taskrc::validate("uda.smell.type=bogus\n");
    assert_eq!(issues.len(), 1, "invalid UDA type must be rejected");
}

// ------------------------------------------------------------------
// Filter and matcher (crate-specific)
// ------------------------------------------------------------------

#[test]
fn crate_test_unicode_plain_text_search_filter_aspect() {
    let task = task_with(&[
        ("description", "Árvíztűrő tükörfúrógép"),
        ("status", "pending"),
    ]);
    assert!(matches_query(&task, "Árvíztűrő"));
    assert!(matches_query(&task, "tükörfúrógép"));
    let other = task_with(&[("description", "nothing here"), ("status", "pending")]);
    assert!(!matches_query(&other, "Árvíztűrő"));
}

#[test]
fn crate_test_utf8_project_filter_aspect() {
    let task = task_with(&[("project", "Çirçös"), ("status", "pending")]);
    assert!(matches_query(&task, "project:Çirçös"));
    let other = task_with(&[("project", "Other"), ("status", "pending")]);
    assert!(!matches_query(&other, "project:Çirçös"));
}

#[test]
fn crate_test_utf8_tag_filter_aspect() {
    let task = task_with(&[("tag", "Zwölf"), ("status", "pending")]);
    assert!(matches_query(&task, "+Zwölf"));
    let other = task_with(&[("status", "pending")]);
    assert!(!matches_query(&other, "+Zwölf"));
}

#[test]
fn crate_test_quoted_filter_value_with_space() {
    let task = task_with(&[("project", "foo bar"), ("status", "pending")]);
    assert!(matches_query(&task, "project:\"foo bar\""));
    let other = task_with(&[("project", "foo"), ("status", "pending")]);
    assert!(!matches_query(&other, "project:\"foo bar\""));
}

#[test]
fn crate_test_pattern_with_space() {
    let task = task_with(&[("description", "foo bar baz"), ("status", "pending")]);
    assert!(matches_query(&task, "/foo bar/"));
    let other = task_with(&[("description", "foo only"), ("status", "pending")]);
    assert!(!matches_query(&other, "/foo bar/"));
}

#[test]
fn crate_test_backslash_description_stored() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("Use this backslash \\\\", None, None, None, None);
    let task = ctx.get(&uuid);
    assert!(task.core.description.contains('\\'));
}

#[test]
fn crate_test_backslash_search_filter_aspect() {
    let task = task_with(&[
        ("description", "Use this backslash \\\\"),
        ("status", "pending"),
    ]);
    assert!(matches_query(&task, "\\\\"));
}

#[test]
fn crate_test_empty_description_task_filter_aspect() {
    let task = task_with(&[("description", ""), ("status", "pending")]);
    assert!(matches_query(&task, ""));
    assert!(!matches_query(&task, "/foo/"));
}

#[test]
fn crate_test_empty_query_matches_all_filter_aspect() {
    let task = task_with(&[("status", "pending")]);
    assert!(matches_query(&task, ""));
    assert!(matches_query(&task, "   "));
}

#[test]
fn crate_test_operator_sugar_spaces_filter_aspect() {
    let task = task_with(&[("project", "A"), ("status", "pending")]);
    assert!(matches_query(&task, "project = A"));
    assert!(matches_query(&task, "project == A"));
    let wrong = task_with(&[("project", "B"), ("status", "pending")]);
    assert!(!matches_query(&wrong, "project = A"));
}

// ==================================================================
// Taskrc parsing, typed getters and save/reload (crate-specific; moved
// from config.rs)
// ==================================================================

static TASKRC_FILE_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn unique_taskrc_path(tag: &str) -> std::path::PathBuf {
    let n = TASKRC_FILE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "tw_rs_config_{tag}_{}_{}.taskrc",
        std::process::id(),
        n
    ))
}

#[test]
fn crate_test_taskrc_parse_file_overrides_defaults() {
    let path = unique_taskrc_path("merge");
    let mut original = Taskrc::default();
    original.set("default.project", "Home");
    original.set("recurrence.limit", "7");
    original.save_to(&path).expect("write temporary taskrc");

    let mut loaded = Taskrc::new();
    loaded.load_defaults();
    loaded.parse_file(&path).expect("parse temporary taskrc");

    assert_eq!(loaded.get("default.project"), Some("Home"));
    assert_eq!(loaded.get_int("recurrence.limit", 1), 7);
    // Defaults that were not overridden survive.
    assert_eq!(loaded.get("due"), Some("7"));
    assert!(loaded.has_file());
    assert_eq!(loaded.file_path(), Some(path.as_path()));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn crate_test_taskrc_parse_comments_and_whitespace() {
    let path = unique_taskrc_path("comments");
    std::fs::write(
        &path,
        "# a full-line comment\n\
         default.project = Home   # inline comment\n\
         foo=bar#baz\n\
         \n\
         regex=0\n",
    )
    .expect("write temporary taskrc");

    let mut config = Taskrc::default();
    config.parse_file(&path).expect("parse temporary taskrc");

    assert_eq!(config.get("default.project"), Some("Home"));
    assert_eq!(config.get("foo"), Some("bar#baz"));
    assert_eq!(config.get("regex"), Some("0"));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn crate_test_taskrc_parse_missing_file_is_error() {
    let path = unique_taskrc_path("missing");
    let _ = std::fs::remove_file(&path);

    let mut config = Taskrc::default();
    assert!(
        config.parse_file(&path).is_err(),
        "reading a nonexistent taskrc must fail"
    );
}

#[test]
fn crate_test_taskrc_validate_reports_issue_kinds() {
    let issues = Taskrc::validate(
        "recurrence.limit=abc\n\
         urgency.inherit=perhaps\n\
         include ~/.task/theme\n\
         data.location=$HOME/.task\n\
         this line has no equals sign\n",
    );

    assert_eq!(issues.len(), 5, "unexpected issues: {issues:?}");
    assert!(issues[0].message.contains("expects an integer value"));
    assert_eq!(issues[0].line, 1);
    // `urgency.inherit` has numeric default `0`, so its inferred kind is Int.
    assert!(issues[1].message.contains("expects an integer value"));
    assert_eq!(issues[1].line, 2);
    assert!(issues[2].message.contains("include"));
    assert_eq!(issues[2].line, 3);
    assert!(issues[3].message.contains("environment variables"));
    assert_eq!(issues[3].line, 4);
    assert!(issues[4].message.contains("expected key=value"));
    assert_eq!(issues[4].line, 5);
}

#[test]
fn crate_test_config_typed_getters() {
    let mut config = Taskrc::default();
    config.set("flag.on", "yes");
    config.set("flag.off", "OFF");
    config.set("ratio", "3.5");
    config.set("count", "12");
    config.set("broken.int", "twelve");

    assert!(config.get_bool("flag.on", false));
    assert!(!config.get_bool("flag.off", true));
    assert!(!config.get_bool("missing", false)); // fallback
    assert_eq!(config.get_float("ratio", 0.0), 3.5);
    assert_eq!(config.get_float("missing", 9.5), 9.5);
    assert_eq!(config.get_int("count", 0), 12);
    assert_eq!(config.get_int("broken.int", 99), 99); // invalid -> fallback
}

#[test]
fn crate_test_config_value_precedence_over_default() {
    let mut config = Taskrc::default();
    assert_eq!(config.get("recurrence.limit"), Some("1"));

    config.set("recurrence.limit", "5");
    assert_eq!(config.get("recurrence.limit"), Some("5"));
    assert_eq!(config.get_int("recurrence.limit", 1), 5);

    // Unrelated defaults are untouched.
    assert_eq!(config.get("due"), Some("7"));
}

#[test]
fn crate_test_taskrc_save_reload_roundtrip() {
    let path = unique_taskrc_path("reload");
    let mut config = Taskrc::default();
    config.set("default.project", "Home");
    config.save_to(&path).expect("save_to");

    let mut loaded = Taskrc::new();
    loaded.load_defaults();
    loaded.parse_file(&path).expect("parse_file");
    loaded.set("default.project", "Temporary");
    loaded.reload().expect("reload");

    assert_eq!(loaded.get("default.project"), Some("Home"));
    assert_eq!(loaded.get("due"), Some("7"));

    let _ = std::fs::remove_file(&path);
}

// due_for_index keeps an annual rule on 1 January across years (no creep).
#[test]
fn crate_test_annual_due_for_index_no_creep() {
    let base = parse_iso8601("2000-01-01T00:00:00Z").expect("base date");
    for offset in 0..=15 {
        let due = due_for_index(base, RecurrenceRule::Months(12), offset).expect("due");
        assert_eq!(
            (due.year(), due.month(), due.day()),
            (2000 + offset as i32, 1, 1),
            "offset {offset}"
        );
    }
}
