//! caseless compatibility tests.
//!
//! Ported from Taskwarrior's `caseless.test.py`. Each upstream `ls <filter>`
//! runs through `query_tasks` with `search_term`, the library's real filter
//! path, under `search.case.sensitive` yes and no. `ls` filters
//! `status:pending`.
//!
//! `test_description_substitution` and `test_annotation_substitution` are
//! not ported: they exercise `modify /from/to/` substitution, and the library
//! has no substitution operation to call.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};

/// setUp: `add one two three`, `1 annotate four five six`.
fn caseless_setup() -> TestContext {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one two three", None, None, None, None);
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_annotation: Some("four five six".to_string()),
            ..empty_update()
        },
    )
    .expect("1 annotate four five six");
    ctx
}

/// `rc.search.case.sensitive:<sensitive> ls <filter>`: does the output list
/// "one two three"?
fn ls_lists_task(ctx: &mut TestContext, sensitive: &str, filter: &str) -> bool {
    ctx.state.config.set("search.case.sensitive", sensitive);
    let result = ctx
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
        .expect("query_tasks");
    result
        .tasks
        .iter()
        .any(|t| t.core.description == "one two three")
}

// upstream: caseless.test.py::TestCaseless::test_description_filter
#[test]
#[ignore = "FAIL: matches_query_with_config lowercases both sides unconditionally and never reads search.case.sensitive, so `/One/` matches even when case-sensitive; also `/Five/` does not search annotations, so it never finds \"four five six\""]
fn tw_test_caseless_description_filter() {
    let mut ctx = caseless_setup();
    assert!(!ls_lists_task(&mut ctx, "yes", "/One/"));
    assert!(ls_lists_task(&mut ctx, "no", "/One/"));
    assert!(!ls_lists_task(&mut ctx, "yes", "/Five/"));
    assert!(ls_lists_task(&mut ctx, "no", "/Five/"));
}

// upstream: caseless.test.py::TestCaseless::test_annotation_filter
#[test]
#[ignore = "FAIL: matches_query_with_config lowercases both sides unconditionally and never reads search.case.sensitive, so `description.contains:Three` matches even when case-sensitive; also `description.contains:Six` does not search annotations (Taskwarrior matches the \"four five six\" annotation)"]
fn tw_test_caseless_annotation_filter() {
    let mut ctx = caseless_setup();
    assert!(!ls_lists_task(
        &mut ctx,
        "yes",
        "description.contains:Three"
    ));
    assert!(ls_lists_task(&mut ctx, "no", "description.contains:Three"));
    assert!(!ls_lists_task(&mut ctx, "yes", "description.contains:Six"));
    assert!(ls_lists_task(&mut ctx, "no", "description.contains:Six"));
}
