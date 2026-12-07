//! Priority filter compatibility tests.
//!
//! Ported from Taskwarrior's `pri_sort.test.py`. `priority.under:X ls` and
//! `priority.over:X ls` are `query_tasks` calls with the same filter text as
//! the search term. Upstream's `runError` cases (no output, non-zero exit)
//! are "nothing matched".

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};

/// setUpClass: `add H pri:H`, `add M pri:M`, `add L pri:L`, `add _`.
fn setup() -> TestContext {
    let mut ctx = TestContext::new();
    for (desc, pri) in [
        ("H", Some("H")),
        ("M", Some("M")),
        ("L", Some("L")),
        ("_", None),
    ] {
        ctx.state
            .add_task(CreateTaskParams {
                description: desc.into(),
                priority: pri.map(Into::into),
                ..empty_params()
            })
            .expect("add");
    }
    ctx
}

/// `<filter> ls`: descriptions of the matching pending tasks.
fn ls(filter: &str) -> Vec<String> {
    let mut ctx = setup();
    let mut listed: Vec<String> = ctx
        .state
        .query_tasks(Query {
            filter: TaskFilter {
                status: Some(TaskStatus::Pending),
                project: None,
                tags: vec![],
                search_term: Some(filter.to_string()),
            },
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 100,
            },
        })
        .expect("ls")
        .tasks
        .into_iter()
        .map(|t| t.core.description)
        .collect();
    listed.sort();
    listed
}

fn assert_listed(filter: &str, expected: &[&str]) {
    let mut expected: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
    expected.sort();
    assert_eq!(ls(filter), expected, "{filter} ls");
}

// ==================================================================
// pri_sort.test.py :: TestPrioritySorting
// ==================================================================

// upstream: pri_sort.test.py::TestPrioritySorting::test_priority_sort_under_H
#[test]
fn tw_test_priority_sort_under_h() {
    assert_listed("priority.under:H", &["M", "L", "_"]);
}

// upstream: pri_sort.test.py::TestPrioritySorting::test_priority_sort_under_M
#[test]
fn tw_test_priority_sort_under_m() {
    assert_listed("priority.under:M", &["L", "_"]);
}

// upstream: pri_sort.test.py::TestPrioritySorting::test_priority_sort_under_L
#[test]
fn tw_test_priority_sort_under_l() {
    assert_listed("priority.under:L", &["_"]);
}

// upstream: pri_sort.test.py::TestPrioritySorting::test_priority_sort_under_blank
#[test]
fn tw_test_priority_sort_under_blank() {
    assert_listed("priority.under:", &[]);
}

// upstream: pri_sort.test.py::TestPrioritySorting::test_priority_sort_over_H
#[test]
fn tw_test_priority_sort_over_h() {
    assert_listed("priority.over:H", &[]);
}

// upstream: pri_sort.test.py::TestPrioritySorting::test_priority_sort_over_M
#[test]
fn tw_test_priority_sort_over_m() {
    assert_listed("priority.over:M", &["H"]);
}

// upstream: pri_sort.test.py::TestPrioritySorting::test_priority_sort_over_L
#[test]
fn tw_test_priority_sort_over_l() {
    assert_listed("priority.over:L", &["H", "M"]);
}

// upstream: pri_sort.test.py::TestPrioritySorting::test_priority_sort_over_blank
#[test]
fn tw_test_priority_sort_over_blank() {
    assert_listed("priority.over:", &["H", "M", "L"]);
}
