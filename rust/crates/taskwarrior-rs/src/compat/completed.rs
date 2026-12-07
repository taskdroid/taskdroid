//! Compatibility tests translated from Taskwarrior's `completed.test.py`.
//!
//! The `completed` report is a `status:completed` query.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};

// upstream: completed.test.py::TestCompleted::test_completed_report
#[test]
fn tw_test_completed_report() {
    let mut ctx = TestContext::new();
    let one = ctx.add("one", None, None, None, None);
    let two = ctx.add("two", None, None, None, None);
    ctx.add("three", None, None, None, None);

    ctx.done(&one).expect("1 done");
    ctx.delete_single(&two).expect("2 delete");

    // `completed`
    let result = ctx
        .state
        .query_tasks(Query {
            filter: TaskFilter {
                status: Some(TaskStatus::Completed),
                project: None,
                tags: vec![],
                search_term: None,
            },
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 100,
            },
        })
        .expect("completed report");
    let shown: Vec<&str> = result
        .tasks
        .iter()
        .map(|t| t.core.description.as_str())
        .collect();
    assert!(shown.contains(&"one"));
    assert!(!shown.contains(&"two"));
    assert!(!shown.contains(&"three"));
}
