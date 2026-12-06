//! Sorting compatibility tests.
//!
//! Ported from Taskwarrior's `sorting.test.py` and `datesort.test.py`
//! (`uda_sort.test.py` is a gap: no UDA sort field). CLI/report formatting and
//! multi-column report sort syntax are not representable through the Rust
//! query API; scenarios are mapped to `Query` sort/pagination behaviour where
//! possible. Unsupported sort fields or filter operators are recorded as
//! ignored known gaps.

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

/// `sorting.test.py::TestSorting::setUpClass`: zero; one (H, A, due
/// yesterday); two (M, B, due today); three (L, C, due tomorrow); four (H, C,
/// due today); then `2 start` starts `one`. Relative dates are local
/// midnights.
fn add_test_sorting_fixture(ctx: &mut TestContext) {
    let midnight = |days: i64| {
        (taskchampion::chrono::Local::now().date_naive() + Duration::days(days))
            .and_hms_opt(0, 0, 0)
            .expect("midnight")
            .and_local_timezone(taskchampion::chrono::Local)
            .single()
            .expect("unambiguous")
            .to_rfc3339()
    };
    ctx.add("zero", None, None, None, None);
    let mut one = None;
    for (desc, priority, project, days) in [
        ("one", "H", "A", -1),
        ("two", "M", "B", 0),
        ("three", "L", "C", 1),
        ("four", "H", "C", 0),
    ] {
        let uuid = ctx
            .state
            .add_task(CreateTaskParams {
                description: desc.into(),
                priority: Some(priority.into()),
                project: Some(project.into()),
                due: Some(midnight(days)),
                ..empty_params()
            })
            .expect("add task");
        if desc == "one" {
            one = Some(uuid);
        }
    }
    ctx.state
        .start_tasks(vec![one.expect("one")])
        .expect("2 start");
}

// ==================================================================
// datesort.test.py :: TestDateSort
//
// Upstream verifies that sorting uses the actual due date, not the rendered
// report date format. The Rust query API has no report formatting, so we
// assert directly on returned task order.
// ==================================================================

// upstream: datesort.test.py::TestDateSort::test_datesort
#[test]
fn tw_test_datesort_due_ascending() {
    let mut ctx = TestContext::new();
    ctx.add("one", Some("2015-01-01T00:00:00Z"), None, None, None);
    ctx.add("two", Some("2015-02-01T00:00:00Z"), None, None, None);
    ctx.add("three", Some("2015-03-01T00:00:00Z"), None, None, None);

    let result = query(&mut ctx, all_filter(), SortField::Due, false, 0, 100);
    assert_eq!(descriptions(&result), vec!["one", "two", "three"]);
}

// ==================================================================
// sorting.test.py :: TestSorting, TestBug438
//
// Both classes build their methods from a TESTS table through
// `__metaclass__ = MetaTestSorting`, which Python 3 ignores, so upstream
// defines these cases but never runs them. The cases are still the spec;
// the ones a SortField can express (due, entry) are ported.
// ==================================================================

// gap: sorting.test.py::TestSorting (TESTS priority, project, start,
//      description and multi-column cases), sorting.test.py::TestBug438
//      (TESTS start and end cases)
//   No SortField for them.

/// `rc.report.list.sort:<field> list`: pending tasks in that order.
fn list_sorted(ctx: &mut TestContext, field: SortField, descending: bool) -> Vec<String> {
    let filter = TaskFilter {
        status: Some(TaskStatus::Pending),
        ..all_filter()
    };
    descriptions(&query(ctx, filter, field, descending, 0, 100))
}

/// `assertRegex(out, "a.+(?:b.+c|c.+b).+d")`: `a` before the unordered pair,
/// which is before `d`, and so on.
fn assert_order(got: &[String], groups: &[&[&str]]) {
    let pos = |name: &str| got.iter().position(|d| d == name).expect(name);
    for pair in groups.windows(2) {
        for a in pair[0] {
            for b in pair[1] {
                assert!(pos(a) < pos(b), "{a} before {b}: {got:?}");
            }
        }
    }
}

// upstream: sorting.test.py::TestSorting (TESTS `due-`)
#[test]
#[ignore = "FAIL: a descending due sort puts tasks without a due date first; Taskwarrior sorts them last in both directions"]
fn tw_test_sorting_due_descending() {
    let mut ctx = TestContext::new();
    add_test_sorting_fixture(&mut ctx);
    let got = list_sorted(&mut ctx, SortField::Due, true);
    assert_order(&got, &[&["three"], &["two", "four"], &["one"], &["zero"]]);
}

// upstream: sorting.test.py::TestSorting (TESTS `due+`)
#[test]
fn tw_test_sorting_due_ascending() {
    let mut ctx = TestContext::new();
    add_test_sorting_fixture(&mut ctx);
    let got = list_sorted(&mut ctx, SortField::Due, false);
    assert_order(&got, &[&["one"], &["two", "four"], &["three"], &["zero"]]);
}

/// TestBug438::setUpClass. `add ... entry:<stamp>` has no library
/// equivalent (CreateTaskParams has no entry), so the six tasks are
/// imported with the same entry/start/end stamps.
fn bug438_fixture() -> TestContext {
    let stamp = Utc::now().timestamp() - 3600;
    let ts = |s: i64| {
        Utc.timestamp_opt(s, 0)
            .single()
            .expect("stamp")
            .format("%Y%m%dT%H%M%SZ")
            .to_string()
    };
    let tasks = [
        ("one older", "pending", stamp, None, None),
        ("one newer", "pending", stamp + 1, None, None),
        ("two older", "pending", stamp + 1, Some(stamp + 11), None),
        ("two newer", "pending", stamp + 1, Some(stamp + 12), None),
        (
            "three older",
            "completed",
            stamp + 1,
            None,
            Some(stamp + 22),
        ),
        (
            "three newer",
            "completed",
            stamp + 1,
            None,
            Some(stamp + 23),
        ),
    ];
    let json: Vec<serde_json::Value> = tasks
        .iter()
        .enumerate()
        .map(|(i, (desc, status, entry, start, end))| {
            let mut t = serde_json::json!({
                "uuid": format!("00000000-0000-4000-8000-{:012}", 6 - i),
                "description": desc,
                "status": status,
                "entry": ts(*entry),
            });
            if let Some(s) = start {
                t["start"] = ts(*s).into();
            }
            if let Some(e) = end {
                t["end"] = ts(*e).into();
            }
            t
        })
        .collect();
    let mut ctx = TestContext::new();
    ctx.import(&serde_json::Value::Array(json).to_string())
        .expect("import");
    ctx
}

// upstream: sorting.test.py::TestBug438 (TESTS `entry+`)
#[test]
fn tw_test_bug438_entry_ascending() {
    let mut ctx = bug438_fixture();
    let got = descriptions(&query(
        &mut ctx,
        all_filter(),
        SortField::Created,
        false,
        0,
        100,
    ));
    assert_order(&got, &[&["one older"], &["one newer"]]);
}

// upstream: sorting.test.py::TestBug438 (TESTS `entry-`)
#[test]
fn tw_test_bug438_entry_descending() {
    let mut ctx = bug438_fixture();
    let got = descriptions(&query(
        &mut ctx,
        all_filter(),
        SortField::Created,
        true,
        0,
        100,
    ));
    assert_order(&got, &[&["one newer"], &["one older"]]);
}

// gap: sorting.test.py::TestSortNone::test_sort_none
//   `sort:none` keeps the selection order; Query always applies a SortSpec.
