//! feature.recurrence compatibility tests.
//!
//! Ported from Taskwarrior's `feature.recurrence.test.py`. Relative dates and
//! `list` come from the `recurrence` module.

#[allow(unused_imports)]
use super::*;

use super::recurrence::{list, local_eom, local_midnight};
use taskchampion::chrono::Local;

/// `eoy`: the last second of the current year, local time.
fn local_eoy() -> String {
    let next_year = Local::now().year() + 1;
    (taskchampion::chrono::NaiveDate::from_ymd_opt(next_year, 1, 1)
        .expect("date")
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        - Duration::seconds(1))
    .and_local_timezone(Local)
    .single()
    .expect("unambiguous")
    .to_rfc3339()
}

// ==================================================================
// feature.recurrence.test.py :: TestRecurrenceProblems
// ==================================================================

// upstream: feature.recurrence.test.py::TestRecurrenceProblems::test_recurring_due_removal
#[test]
fn tw_test_recurring_due_removal() {
    let mut ctx = TestContext::new();
    // `add foo recur:yearly due:eoy`, `list`
    let due = local_eoy();
    let template = ctx.add("foo", Some(&due), Some("yearly"), None, None);
    list(&mut ctx);
    let children = ctx.pending_children(&template);
    assert_eq!(children.len(), 1);

    // `2 modify due:` fails.
    let err = ctx
        .update(
            &children[0].core.uuid,
            UpdateTaskParams {
                due: Some(String::new()),
                ..empty_update()
            },
        )
        .expect_err("removing due from an instance must fail")
        .to_string();
    assert!(
        err.contains("cannot remove the due date from a recurring task"),
        "got: {err}"
    );

    // `list`: "1 task", and no 1969 date.
    let listed = list(&mut ctx);
    assert_eq!(listed.len(), 1);
    let listed_due = parse_iso8601(listed[0].core.due.as_deref().expect("due")).expect("parse");
    assert_eq!(listed_due, parse_iso8601(&due).expect("parse"));
}

// upstream: feature.recurrence.test.py::TestRecurrenceProblems::test_recurring_not_as_epoch
//
// `info 1` renders `until` with dateformat.info; the library's equivalent is
// the snapshot's `until`, which must be a date, not a bare epoch.
#[test]
fn tw_test_recurring_not_as_epoch() {
    let mut ctx = TestContext::new();
    // `add foo due:today recur:yearly until:eom`
    let until = local_eom();
    let uuid = ctx.add(
        "foo",
        Some(&local_midnight(0)),
        Some("yearly"),
        Some(&until),
        None,
    );

    let got = ctx.get(&uuid).core.until.expect("until is set");
    assert!(
        !(got.len() == 10 && got.chars().all(|c| c.is_ascii_digit())),
        "until rendered as epoch: {got}"
    );
    assert_eq!(
        parse_iso8601(&got).expect("until is a date"),
        parse_iso8601(&until).expect("parse")
    );
}
