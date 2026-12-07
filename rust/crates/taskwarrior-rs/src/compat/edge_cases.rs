//! Edge-case compatibility tests with no dedicated owning compat module.
//!
//! `quotes.test.py` is n/a: every method tests shell quoting or the CLI
//! argument parser's handling of slashes and backslashes (`add 'a/b'`,
//! `modify "/a b/a\\/b/"`, `add one\\`). The library takes descriptions and
//! annotations as verbatim strings, so there is no parsing step to test.

#[allow(unused_imports)]
use super::*;

// ==================================================================
// tw-1837.test.py :: TestBug1837
// ==================================================================

// upstream: tw-1837.test.py::TestBug1837::test_chinese_character_search
#[test]
fn tw_test_tw1837_chinese_character_search() {
    // `add 中文测试zzz`, then `/中/ info` must find it (`info` fails when
    // nothing matches).
    let task = task_with(&[("description", "中文测试zzz"), ("status", "pending")]);
    assert!(
        matches_query(&task, "/中/"),
        "Chinese character search should match"
    );
}
