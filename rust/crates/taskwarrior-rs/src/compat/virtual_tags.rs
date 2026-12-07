//! virtual tag compatibility tests.
//!
//! Ported from Taskwarrior's `tag.test.py` (`TestVirtualTags`,
//! `TestVirtualTagUDA`, `TestVirtualTagORPHAN`, `TestDuplicateTags`,
//! `TestIssue3957`). `+TAG all` / `-TAG all` are `query_tasks` calls over
//! every status with the same filter text as the search term. Relative dates
//! (`today`, `eow`, `eom`, `eonm`) are local, with Taskwarrior's default
//! `weekstart=sunday`.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};
use crate::utils::is_virtual_tag_name;
use taskchampion::chrono::{Local, NaiveDate};

fn local_end_of(date: NaiveDate) -> String {
    date.and_hms_opt(23, 59, 59)
        .expect("time")
        .and_local_timezone(Local)
        .single()
        .expect("unambiguous")
        .to_rfc3339()
}

fn first_of_month(year: i32, month: u32, add: u32) -> NaiveDate {
    let m0 = month - 1 + add;
    NaiveDate::from_ymd_opt(year + (m0 / 12) as i32, m0 % 12 + 1, 1).expect("date")
}

/// `today`: local midnight.
fn today() -> String {
    Local::now()
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_local_timezone(Local)
        .single()
        .expect("unambiguous")
        .to_rfc3339()
}

/// `eow`: the last second of Saturday this week (weeks start on Sunday).
fn eow() -> String {
    let today = Local::now().date_naive();
    let to_saturday = 6 - today.weekday().num_days_from_sunday() as i64;
    local_end_of(today + Duration::days(to_saturday))
}

/// `eom`: the last second of this month.
fn eom() -> String {
    let t = Local::now().date_naive();
    local_end_of(first_of_month(t.year(), t.month(), 1) - Duration::days(1))
}

/// `eonm`: the last second of next month.
fn eonm() -> String {
    let t = Local::now().date_naive();
    local_end_of(first_of_month(t.year(), t.month(), 2) - Duration::days(1))
}

/// `<filter> all` (or with a status): descriptions of the matching tasks.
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
                limit: 1000,
            },
        })
        .expect("query")
        .tasks
        .into_iter()
        .map(|t| t.core.description)
        .collect()
}

/// `assertIn` / `assertNotIn` on the descriptions listed for `filter all`.
fn check(ctx: &mut TestContext, filter: &str, present: &[&str], absent: &[&str]) {
    let out = listed(ctx, filter, None);
    for name in present {
        assert!(
            out.iter().any(|d| d == name),
            "`{filter} all` lists {name}: {out:?}"
        );
    }
    for name in absent {
        assert!(
            !out.iter().any(|d| d == name),
            "`{filter} all` omits {name}: {out:?}"
        );
    }
}

/// TestVirtualTags::setUpClass.
fn fixture() -> TestContext {
    let mut ctx = TestContext::new();
    // `log completed`
    ctx.state
        .add_task(CreateTaskParams {
            description: "completed".into(),
            status: TaskStatus::Completed,
            ..empty_params()
        })
        .expect("log completed");
    // `add deleted`, `1 delete`
    let deleted = ctx.add("deleted", None, None, None, None);
    ctx.delete_single(&deleted).expect("1 delete");
    // `add minimal`
    let minimal = ctx.add("minimal", None, None, None, None);
    // `add maximal +tag pro:PRO pri:H due:today`, `3 start`, `3 annotate note`
    let maximal = ctx
        .state
        .add_task(CreateTaskParams {
            description: "maximal".into(),
            tags: vec!["tag".into()],
            project: Some("PRO".into()),
            priority: Some("H".into()),
            due: Some(today()),
            ..empty_params()
        })
        .expect("add maximal");
    ctx.state
        .start_tasks(vec![maximal.clone()])
        .expect("3 start");
    ctx.update(
        &maximal,
        UpdateTaskParams {
            add_annotation: Some("note".into()),
            ..empty_update()
        },
    )
    .expect("3 annotate note");
    // `add blocked depends:2`
    let blocked = ctx.add("blocked", None, None, None, None);
    ctx.update(
        &blocked,
        UpdateTaskParams {
            add_depends: vec![minimal],
            ..empty_update()
        },
    )
    .expect("depends:2");
    // `add due_eom due:eom`, `add due_eow due:eow`
    ctx.add("due_eom", Some(&eom()), None, None, None);
    ctx.add("due_eow", Some(&eow()), None, None, None);
    // `add is_recurring due:eonm recur:weekly`
    ctx.add("is_recurring", Some(&eonm()), Some("weekly"), None, None);
    // `add is_scheduled scheduled:eonm`
    ctx.state
        .add_task(CreateTaskParams {
            description: "is_scheduled".into(),
            scheduled: Some(eonm()),
            ..empty_params()
        })
        .expect("add is_scheduled");
    ctx
}

const ALL7: [&str; 7] = [
    "completed",
    "deleted",
    "minimal",
    "maximal",
    "blocked",
    "due_eom",
    "due_eow",
];

/// `+TAG all` lists exactly `with` among the seven named tasks, and
/// `-TAG all` lists the rest.
fn check_split(tag: &str, with: &[&str]) {
    let mut ctx = fixture();
    let without: Vec<&str> = ALL7.iter().copied().filter(|n| !with.contains(n)).collect();
    check(&mut ctx, &format!("+{tag}"), with, &without);
    check(&mut ctx, &format!("-{tag}"), &without, with);
}

// ==================================================================
// tag.test.py :: TestVirtualTags
// ==================================================================

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_COMPLETED
#[test]
fn tw_test_virtual_tag_completed() {
    check_split("COMPLETED", &["completed"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_DELETED
#[test]
fn tw_test_virtual_tag_deleted() {
    check_split("DELETED", &["deleted"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_PENDING
#[test]
fn tw_test_virtual_tag_pending() {
    check_split(
        "PENDING",
        &["minimal", "maximal", "blocked", "due_eom", "due_eow"],
    );
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_TAGGED
#[test]
fn tw_test_virtual_tag_tagged() {
    check_split("TAGGED", &["maximal"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_OVERDUE
#[test]
fn tw_test_virtual_tag_overdue() {
    check_split("OVERDUE", &["maximal"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_BLOCKED
#[test]
fn tw_test_virtual_tag_blocked() {
    check_split("BLOCKED", &["blocked"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_BLOCKING
#[test]
fn tw_test_virtual_tag_blocking() {
    check_split("BLOCKING", &["minimal"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_UNBLOCKED
#[test]
fn tw_test_virtual_tag_unblocked() {
    check_split(
        "UNBLOCKED",
        &[
            "completed",
            "deleted",
            "minimal",
            "maximal",
            "due_eom",
            "due_eow",
        ],
    );
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_YEAR
#[test]
fn tw_test_virtual_tag_year() {
    let mut ctx = fixture();
    let (with, without) = (
        ["maximal", "due_eom"],
        ["completed", "deleted", "minimal", "blocked"],
    );
    check(&mut ctx, "+YEAR", &with, &without);
    check(&mut ctx, "-YEAR", &without, &with);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_MONTH
//
// maximal and due_eow are ignored upstream: they may fall in another month.
#[test]
fn tw_test_virtual_tag_month() {
    let mut ctx = fixture();
    let (with, without) = (["due_eom"], ["completed", "deleted", "minimal", "blocked"]);
    check(&mut ctx, "+MONTH", &with, &without);
    check(&mut ctx, "-MONTH", &without, &with);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_WEEK
//
// maximal and due_eom are ignored upstream: they may fall in another week.
#[test]
#[ignore = "FAIL: the library's week (`+WEEK`, `sow`, `eow`) always starts on Monday and ignores weekstart (Taskwarrior's default is sunday), so on a Sunday due:eow (next Saturday) is not +WEEK; on the other six days this test passes"]
fn tw_test_virtual_tag_week() {
    let mut ctx = fixture();
    let (with, without) = (["due_eow"], ["completed", "deleted", "minimal", "blocked"]);
    check(&mut ctx, "+WEEK", &with, &without);
    check(&mut ctx, "-WEEK", &without, &with);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_ACTIVE
#[test]
fn tw_test_virtual_tag_active() {
    check_split("ACTIVE", &["maximal"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_ANNOTATED
#[test]
fn tw_test_virtual_tag_annotated() {
    check_split("ANNOTATED", &["maximal"]);
}

// n/a: tag.test.py::TestVirtualTags::test_virtual_tags_helper
//   The `_tags` helper command's listing.

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_READY
#[test]
fn tw_test_virtual_tag_ready() {
    let mut ctx = fixture();
    check(&mut ctx, "+READY", &[], &["is_scheduled"]);
    check(&mut ctx, "-READY", &["is_scheduled"], &[]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_SCHEDULED
#[test]
fn tw_test_virtual_tag_scheduled() {
    let mut ctx = fixture();
    check(&mut ctx, "+SCHEDULED", &["is_scheduled"], &[]);
    check(&mut ctx, "-SCHEDULED", &[], &["is_scheduled"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_TEMPLATE
#[test]
fn tw_test_virtual_tag_template() {
    let mut ctx = fixture();
    let with = listed(&mut ctx, "+TEMPLATE", Some(TaskStatus::Recurring));
    assert!(with.iter().any(|d| d == "is_recurring"), "{with:?}");
    let without = listed(&mut ctx, "-TEMPLATE", Some(TaskStatus::Recurring));
    assert!(!without.iter().any(|d| d == "is_recurring"), "{without:?}");
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_INSTANCE
#[test]
fn tw_test_virtual_tag_instance() {
    let mut ctx = fixture();
    let with = listed(&mut ctx, "+INSTANCE", Some(TaskStatus::Pending));
    assert!(with.iter().any(|d| d == "is_recurring"), "{with:?}");
    let without = listed(&mut ctx, "-INSTANCE", Some(TaskStatus::Pending));
    assert!(!without.iter().any(|d| d == "is_recurring"), "{without:?}");
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_UNTIL
#[test]
fn tw_test_virtual_tag_until() {
    let mut ctx = fixture();
    // `add has_until until:eonm`
    ctx.state
        .add_task(CreateTaskParams {
            description: "has_until".into(),
            until: Some(eonm()),
            ..empty_params()
        })
        .expect("add has_until");
    check(&mut ctx, "+UNTIL", &["has_until"], &[]);
    check(&mut ctx, "-UNTIL", &[], &["has_until"]);
}

// upstream: tag.test.py::TestVirtualTags::test_virtual_tag_WAITING
#[test]
fn tw_test_virtual_tag_waiting() {
    let mut ctx = fixture();
    // `add is_waiting wait:eonm`
    ctx.add("is_waiting", None, None, None, Some(&eonm()));
    check(&mut ctx, "+WAITING", &["is_waiting"], &[]);
    check(&mut ctx, "-WAITING", &[], &["is_waiting"]);
}

// ==================================================================
// tag.test.py :: TestVirtualTagUDA, TestVirtualTagORPHAN
// ==================================================================

fn add_animal(ctx: &mut TestContext) {
    ctx.state
        .add_task(CreateTaskParams {
            description: "one".into(),
            udas: vec![UdaPair {
                key: "animal".into(),
                value: "donkey".into(),
            }],
            ..empty_params()
        })
        .expect("add one animal:donkey");
}

// upstream: tag.test.py::TestVirtualTagUDA::test_virtual_tag_UDA
#[test]
fn tw_test_virtual_tag_uda() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("uda.animal.type", "string");
    ctx.state.config.set("uda.animal.label", "Animal");
    add_animal(&mut ctx);
    ctx.add("two", None, None, None, None);
    check(&mut ctx, "+UDA", &["one"], &["two"]);
}

// upstream: tag.test.py::TestVirtualTagORPHAN::test_virtual_tag_ORPHAN
#[test]
fn tw_test_virtual_tag_orphan() {
    let mut ctx = TestContext::new();
    // `add one rc.uda.animal.type:string rc.uda.animal.label:Animal
    // animal:donkey`: the UDA is defined for this command only.
    let saved = ctx.state.config.clone();
    ctx.state.config.set("uda.animal.type", "string");
    ctx.state.config.set("uda.animal.label", "Animal");
    add_animal(&mut ctx);
    ctx.state.config = saved;
    ctx.add("two", None, None, None, None);
    check(&mut ctx, "+ORPHAN", &["one"], &["two"]);
}

// ==================================================================
// tag.test.py :: TestDuplicateTags
// ==================================================================

// upstream: tag.test.py::TestDuplicateTags::test_duplicate_tags
#[test]
#[ignore = "FAIL: upper-case tag names are reserved for synthetic tags, so `tags:A,A,B,C,C,C` is rejected (`invalid tag \"A\"`)"]
fn tw_test_duplicate_tags() {
    let mut ctx = TestContext::new();
    // `add one tags:A,A,B,C,C,C`
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "one".into(),
            tags: ["A", "A", "B", "C", "C", "C"].map(String::from).to_vec(),
            ..empty_params()
        })
        .expect("add one tags:A,A,B,C,C,C");
    // `_get 1.tags`: "A,B,C"
    let mut tags: Vec<String> = ctx
        .get(&uuid)
        .core
        .tags
        .into_iter()
        .filter(|t| !is_virtual_tag_name(t))
        .collect();
    tags.sort();
    assert_eq!(tags, ["A", "B", "C"]);
}

// n/a: tag.test.py::TestListAllTags::test_list_all_tags
//   The `tags` report and `list.all.tags`.

// ==================================================================
// tag.test.py :: TestIssue3957
// ==================================================================

fn user_tags_of(ctx: &mut TestContext, uuid: &str) -> Vec<String> {
    let mut tags: Vec<String> = ctx
        .get(uuid)
        .core
        .tags
        .into_iter()
        .filter(|t| !is_virtual_tag_name(t))
        .collect();
    tags.sort();
    tags
}

// upstream: tag.test.py::TestIssue3957::test_tag_dashes_and_utf8_glyphs
#[test]
#[ignore = "FAIL: tags containing `-` are rejected (`invalid tag \"this-test\"`); upstream accepts any non-whitespace after the first character"]
fn tw_test_tag_dashes_and_utf8_glyphs() {
    let mut ctx = TestContext::new();
    let crab = "\u{1f980}";
    let mut testtags = vec![
        "this-test".to_string(),
        "that-test.foo".to_string(),
        format!("foo-{crab}"),
    ];
    let add = |ctx: &mut TestContext, desc: &str, tags: Vec<String>| {
        ctx.state
            .add_task(CreateTaskParams {
                description: desc.into(),
                tags,
                ..empty_params()
            })
            .expect("add")
    };
    let one = add(&mut ctx, "one", testtags.clone());
    testtags.sort();
    assert_eq!(user_tags_of(&mut ctx, &one), testtags);

    let two = add(&mut ctx, "two", vec!["x".into()]);
    assert_eq!(user_tags_of(&mut ctx, &two), ["x"]);

    let three = add(&mut ctx, "three", vec![crab.to_string()]);
    assert_eq!(user_tags_of(&mut ctx, &three), [crab]);
}
