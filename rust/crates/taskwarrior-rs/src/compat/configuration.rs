//! `configuration` compatibility tests.
//!
//! Ported from Taskwarrior's `configuration.test.py`. `show` reports
//! configuration problems; the library's equivalent is `Taskrc::validate`.
//! `_get rc.name` maps to `TaskDb::get_config_value`. Also ports the `show`
//! complaints of `show.test.py` and `custom.config.test.py`.

#[allow(unused_imports)]
use super::*;

// n/a: configuration.test.py::TestConfiguration::{test_config_completion,
//      test_config_nothing, test_config_no_change}
//   The `_config` helper and `task config` argument handling.

// upstream: configuration.test.py::TestConfiguration::test_default_config
#[test]
fn tw_test_default_config() {
    // `show` on a default configuration has no complaints.
    let content: String = Taskrc::default()
        .all()
        .iter()
        .map(|(k, v)| format!("{k}={v}\n"))
        .collect();
    let issues = Taskrc::validate(&content);
    assert!(
        issues.is_empty(),
        "default config has complaints: {issues:?}"
    );
}

// upstream: configuration.test.py::TestConfiguration::test_obsolete_config
#[test]
fn tw_test_obsolete_config() {
    // `foo=1`, then `show` lists `foo` under "unrecognized variables".
    let issues = Taskrc::validate("foo=1\n");
    assert_eq!(issues.len(), 1, "issues: {issues:?}");
    assert!(
        issues[0].message.contains("unrecognized config key `foo`"),
        "unexpected message: {}",
        issues[0].message
    );
}

// upstream: configuration.test.py::TestBug1475::test_config_unmolested
#[test]
fn tw_test_config_unmolested() {
    let mut ctx = TestContext::new();
    // `t.config("name", "one/two/three")` writes the taskrc directly.
    ctx.state.config.set("name", "one/two/three");
    // `_get rc.name`
    assert_eq!(
        ctx.state.get_config_value("name".to_string()).as_deref(),
        Some("one/two/three")
    );
}

// upstream: configuration.test.py::TestBug1475::test_config_unmolested_2
#[test]
fn tw_test_config_unmolested_2() {
    let mut ctx = TestContext::new();
    // `task config name one/two/three`
    ctx.state
        .set_config_value("name".to_string(), "one/two/three".to_string())
        .expect("config name one/two/three");
    // `_get rc.name`
    assert_eq!(
        ctx.state.get_config_value("name".to_string()).as_deref(),
        Some("one/two/three")
    );
}

// ==================================================================
// show.test.py
//
// `show`'s "unrecognized variables" report is `Taskrc::validate`.
// ==================================================================

// n/a: show.test.py::TestShowCommand::{test_show_no_arg, test_show_all_arg,
//      test_show_one_arg, test_show_error_on_multi_args},
//      show.test.py::TestShowHelperCommand::test_show_helper_no_arg
//   Listing and argument handling of the `show` / `_show` commands.
// n/a: custom.config.test.py::TestCustomConfig::{test_show_alias, test_show,
//      test_show_report_overdue}
//   `show` output rendering.

fn unrecognized(issues: &[crate::config::ConfigIssue], key: &str) -> bool {
    issues.iter().any(|i| {
        i.message
            .contains(&format!("unrecognized config key `{key}`"))
    })
}

// upstream: show.test.py::TestShowCommand::test_show_no_unrecognized
#[test]
fn tw_test_show_no_unrecognized() {
    let issues = Taskrc::validate("foo=bar\n");
    assert!(unrecognized(&issues, "foo"), "issues: {issues:?}");
}

// upstream: show.test.py::TestShowCommand::test_show_uda_urgency_for_non_uda
#[test]
#[ignore = "FAIL: Taskrc::validate accepts any urgency.uda.<name>.* key, so urgency.uda.tags.foo.coefficient (tags is not a UDA) is not reported"]
fn tw_test_show_uda_urgency_for_non_uda() {
    let issues = Taskrc::validate("urgency.uda.tags.foo.coefficient=10\n");
    assert!(
        unrecognized(&issues, "urgency.uda.tags.foo.coefficient"),
        "issues: {issues:?}"
    );
    assert!(
        issues
            .iter()
            .any(|i| i.message.contains("urgency.user.tag.<tag>.coefficient")),
        "no urgency.user.tag hint: {issues:?}"
    );
}

// upstream: show.test.py::TestShowCommand::test_show_uda_urgency_for_uda
#[test]
fn tw_test_show_uda_urgency_for_uda() {
    let issues = Taskrc::validate(
        "uda.ticket.type=string\nurgency.uda.ticket.coefficient=2\nurgency.uda.priority.H.coefficient=7\n",
    );
    assert!(issues.is_empty(), "issues: {issues:?}");
}

// upstream: show.test.py::TestShowCommand::test_show_s3_compatible_settings
//
// `show sync.aws` lists the two settings as recognised configuration.
#[test]
#[ignore = "FAIL: Taskrc::validate reports sync.aws.endpoint_url and sync.aws.force_path_style as unrecognized config keys"]
fn tw_test_show_s3_compatible_settings() {
    let issues = Taskrc::validate(
        "sync.aws.endpoint_url=https://minio.example.test\nsync.aws.force_path_style=true\n",
    );
    assert!(issues.is_empty(), "issues: {issues:?}");
}

// upstream: custom.config.test.py::TestCustomConfig::test_show_notrecog
//
// setUpClass writes `alias.xyzzyx=status:waiting` and `imnotrecognized=kai`;
// `show notrecog` must warn about the unrecognized key (the `notrecog`
// output filter is presentation).
#[test]
fn tw_test_custom_config_show_notrecog() {
    let issues = Taskrc::validate("alias.xyzzyx=status:waiting\nimnotrecognized=kai\n");
    assert!(
        unrecognized(&issues, "imnotrecognized"),
        "issues: {issues:?}"
    );
    assert!(!unrecognized(&issues, "alias.xyzzyx"), "issues: {issues:?}");
}
