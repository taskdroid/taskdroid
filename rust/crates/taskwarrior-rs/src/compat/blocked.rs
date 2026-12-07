//! blocked compatibility tests (TW: blocked.test.py).
//!
//! The `blocking` report is a `+BLOCKING` query over pending tasks.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};

// upstream: blocked.test.py::TestBug1381::test_blocking
#[test]
fn tw_test_bug_1381_blocking() {
    let mut ctx = TestContext::new();

    // `add blocks`, `add dep:1 blocked`
    let blocks = ctx.add("blocks", None, None, None, None);
    let blocked = ctx.add("blocked", None, None, None, None);
    ctx.update(
        &blocked,
        UpdateTaskParams {
            add_depends: vec![blocks.clone()],
            ..empty_update()
        },
    )
    .expect("dep:1");

    // `blocking`
    let result = ctx
        .state
        .query_tasks(Query {
            filter: TaskFilter {
                status: Some(TaskStatus::Pending),
                project: None,
                tags: vec![],
                search_term: Some("+BLOCKING".to_string()),
            },
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 100,
            },
        })
        .expect("blocking report");
    let shown: Vec<&str> = result
        .tasks
        .iter()
        .map(|t| t.core.description.as_str())
        .collect();
    assert!(shown.contains(&"blocks"), "shown: {shown:?}");
    assert!(!shown.contains(&"blocked"), "shown: {shown:?}");
}
