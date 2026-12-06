//! recurrence compatibility tests.
//!
//! Ported from Taskwarrior's `recurrence.test.py` and `upgrade.test.py`. Relative dates
//! (`today`, `tomorrow`, `yesterday`, `eom`, `friday`) are computed in local
//! time as Taskwarrior does. `list` is a `query_tasks` call, which runs the
//! same maintenance pass (recurrence generation, until expiry). Where
//! upstream uses `faketime`, a fresh context is built with every timestamp
//! shifted by the same offset instead of moving the clock.
//!
//! Child edits in Taskwarrior ask whether to propagate to the rest of the
//! series; the library has no such choice and behaves like "n" for child
//! modifications. The "y" branches have no test.

#[allow(unused_imports)]
use super::*;

use crate::query::{Pagination, Query, SortSpec, TaskFilter};
use taskchampion::chrono::Local;

// gap: recurrence.test.py::TestRecurrenceSorting::*
//   Sorting by recurrence: no SortField for it.
// gap: recurrence.test.py::TestAppendPrependRecurrence::*
//   Editing an instance and propagating to the series ("y"): the library
//   has no propagate option.

/// Local midnight `days` days from today, as RFC 3339.
pub(super) fn local_midnight(days: i64) -> String {
    let date = Local::now().date_naive() + Duration::days(days);
    date.and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_local_timezone(Local)
        .single()
        .expect("unambiguous local midnight")
        .to_rfc3339()
}

/// `eom`: the last second of the current month, local time.
pub(super) fn local_eom() -> String {
    let today = Local::now().date_naive();
    let (y, m) = if today.month() == 12 {
        (today.year() + 1, 1)
    } else {
        (today.year(), today.month() + 1)
    };
    let first_next = taskchampion::chrono::NaiveDate::from_ymd_opt(y, m, 1).expect("date");
    (first_next.and_hms_opt(0, 0, 0).expect("midnight") - Duration::seconds(1))
        .and_local_timezone(Local)
        .single()
        .expect("unambiguous")
        .to_rfc3339()
}

/// `friday`: the next Friday after today, local midnight.
fn local_next_friday() -> String {
    let today = Local::now().date_naive();
    let mut days = 1;
    while (today + Duration::days(days)).weekday() != Weekday::Fri {
        days += 1;
    }
    local_midnight(days)
}

/// `task list`: pending tasks, after the maintenance pass.
pub(super) fn list(ctx: &mut TestContext) -> Vec<TaskSnapshot> {
    ctx.state
        .query_tasks(Query {
            filter: TaskFilter {
                status: Some(TaskStatus::Pending),
                project: None,
                tags: vec![],
                search_term: None,
            },
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 1000,
            },
        })
        .expect("list")
        .tasks
}

fn count_listed(ctx: &mut TestContext, description: &str) -> usize {
    list(ctx)
        .iter()
        .filter(|t| t.core.description == description)
        .count()
}

// ==================================================================
// recurrence.test.py :: TestRecurrenceDisabled
// ==================================================================

// upstream: recurrence.test.py::TestRecurrenceDisabled::test_reccurence_disabled
#[test]
#[ignore = "FAIL: the `recurrence` config key is never read; apply_maintenance generates instances whenever recurrence.limit > 0"]
fn tw_test_recurrence_disabled() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("recurrence", "0");
    // `add due:today recur:daily Recurrent task.`
    let due = local_midnight(0);
    let template = ctx.add("Recurrent task.", Some(&due), Some("daily"), None, None);

    // `list` finds nothing: no instance was generated.
    assert!(list(&mut ctx).is_empty(), "no pending instance");
    assert!(ctx.pending_children(&template).is_empty());
}

// ==================================================================
// recurrence.test.py :: TestRecurrenceLimit
// ==================================================================

// upstream: recurrence.test.py::TestRecurrenceLimit::test_recurrence_limit
#[test]
fn tw_test_recurrence_limit() {
    let mut ctx = TestContext::new();
    // `add one due:tomorrow recur:weekly`
    let due = local_midnight(1);
    ctx.add("one", Some(&due), Some("weekly"), None, None);

    // `list` (default recurrence.limit=1)
    assert_eq!(count_listed(&mut ctx, "one"), 1);

    // `list rc.recurrence.limit:4`
    ctx.state.config.set("recurrence.limit", "4");
    assert_eq!(count_listed(&mut ctx, "one"), 4);
}

// ==================================================================
// recurrence.test.py :: TestRecurrenceWeekdays
// ==================================================================

// upstream: recurrence.test.py::TestRecurrenceWeekdays::test_recurrence_weekdays
#[test]
#[ignore = "FAIL: weekday skipping is evaluated on the UTC date, so outside UTC a local Friday-midnight due (Thursday in UTC east of Greenwich) advances to local Saturday instead of Monday"]
fn tw_test_recurrence_weekdays() {
    let mut ctx = TestContext::new();
    // `add due:friday recur:weekdays one`
    let due = local_next_friday();
    let template = ctx.add("one", Some(&due), Some("weekdays"), None, None);

    // `list`, then `_get 2.due`
    list(&mut ctx);
    let first = ctx.pending_children(&template);
    assert_eq!(first.len(), 1);
    let friday = parse_iso8601(first[0].core.due.as_deref().expect("due")).expect("parse");

    // `list rc.recurrence.limit:2`, then `_get 3.due`
    ctx.state.config.set("recurrence.limit", "2");
    list(&mut ctx);
    let mut dues: Vec<_> = ctx
        .pending_children(&template)
        .iter()
        .map(|c| parse_iso8601(c.core.due.as_deref().expect("due")).expect("parse"))
        .collect();
    dues.sort();
    assert_eq!(dues.len(), 2);
    assert_eq!(dues[0], friday);
    // Friday and Monday: the weekend is skipped.
    assert_eq!(
        dues[1].with_timezone(&Local).weekday(),
        Weekday::Mon,
        "second instance: {}",
        dues[1]
    );
    assert!(dues[1] - dues[0] >= Duration::hours(70));
}

// ==================================================================
// recurrence.test.py :: TestRecurrenceUntil
// ==================================================================

/// `add one due:now+1minute recur:PT1H until:now+125minutes`, as seen
/// `offset` after it was added.
fn add_until_task(ctx: &mut TestContext, offset: Duration) {
    let t0 = Utc::now() - offset;
    let due = (t0 + Duration::minutes(1)).to_rfc3339();
    let until = (t0 + Duration::minutes(125)).to_rfc3339();
    ctx.add("one", Some(&due), Some("PT1H"), Some(&until), None);
}

// upstream: recurrence.test.py::TestRecurrenceUntil::test_recurrence_until
#[test]
#[ignore = "FAIL: three hours in, upstream lists the instances due at +1min, +61min and +121min; the library generates no past-due instances and expires the series once `until` has passed, so it lists none"]
fn tw_test_recurrence_until() {
    // `list`: one instance (due now+1min).
    let mut ctx = TestContext::new();
    add_until_task(&mut ctx, Duration::zero());
    assert_eq!(count_listed(&mut ctx, "one"), 1);

    // `faketime +3h`, `list`: instances at +1min, +61min, +121min.
    let mut ctx = TestContext::new();
    add_until_task(&mut ctx, Duration::hours(3));
    assert_eq!(count_listed(&mut ctx, "one"), 3);

    // `faketime +24h`: `( status:pending or status:recurring ) count` is 0;
    // the instances expired and were deleted.
    let mut ctx = TestContext::new();
    add_until_task(&mut ctx, Duration::hours(24));
    list(&mut ctx);
    let live = ctx
        .all_tasks()
        .iter()
        .filter(|t| matches!(t.core.status, TaskStatus::Pending | TaskStatus::Recurring))
        .count();
    assert_eq!(live, 0);
}

// ==================================================================
// recurrence.test.py :: TestRecurrenceTasks
// ==================================================================

// upstream: recurrence.test.py::TestRecurrenceTasks::test_change_propagation
//
// The two "propagate" branches (`3 modify complex3` answered y, and the
// second `3 delete`) need the CLI's propagation prompt; the library's
// equivalents are the non-propagating update and delete_task_single. The
// "do not propagate" branches are ported.
#[test]
#[ignore = "FAIL: ensure_recurrence_instances does not generate the instance due today plus the limit's future one; Taskwarrior lists two `complex` instances for due:today"]
fn tw_test_change_propagation() {
    let mut ctx = TestContext::new();
    // setUp: `add simple`, `add complex due:today recur:daily`
    ctx.add("simple", None, None, None, None);
    let due = local_midnight(0);
    let template = ctx.add("complex", Some(&due), Some("daily"), None, None);

    // `minimal`: 1 simple, 3 complex, 4 complex
    let listed = list(&mut ctx);
    assert_eq!(
        listed
            .iter()
            .filter(|t| t.core.description == "simple")
            .count(),
        1
    );
    let mut children = ctx.pending_children(&template);
    children.sort_by(|a, b| a.core.due.cmp(&b.core.due));
    assert_eq!(children.len(), 2, "two complex instances");
    let (three, four) = (children[0].core.uuid.clone(), children[1].core.uuid.clone());

    // `3 modify complex2`, answer n: only task 3 changes.
    ctx.update(
        &three,
        UpdateTaskParams {
            description: Some("complex2".to_string()),
            ..empty_update()
        },
    )
    .expect("3 modify complex2");
    assert_eq!(ctx.get(&three).core.description, "complex2");
    assert_eq!(ctx.get(&four).core.description, "complex");

    // `3 delete`, answer y (to the delete) without propagating: one task.
    ctx.delete_single(&three).expect("3 delete");
    assert_eq!(ctx.get(&three).core.status, TaskStatus::Deleted);
    assert_eq!(ctx.get(&four).core.status, TaskStatus::Pending);
}

// ==================================================================
// recurrence.test.py :: TestBug972
// ==================================================================

// upstream: recurrence.test.py::TestBug972::test_interpretation_of_seven
#[test]
#[ignore = "FAIL: the error text is `Unsupported recurrence rule: 2`; upstream reports \"The duration value '2' is not supported.\""]
fn tw_test_bug_972() {
    let mut ctx = TestContext::new();
    // `add one due:now recur:2`
    let result = ctx.state.add_task(CreateTaskParams {
        description: "one".into(),
        recurrence: Some("2".into()),
        due: Some(Utc::now().to_rfc3339()),
        ..empty_params()
    });
    let err = result.expect_err("recur:2 must be rejected").to_string();
    assert!(
        err.contains("The duration value '2' is not supported."),
        "got: {err}"
    );
}

// ==================================================================
// recurrence.test.py :: TestDeletionRecurrence
// ==================================================================

// upstream: recurrence.test.py::TestDeletionRecurrence::test_delete_parent
#[test]
fn tw_test_delete_parent() {
    let mut ctx = TestContext::new();
    // `add one due:eom recur:daily`, `list`
    let due = local_eom();
    let template = ctx.add("one", Some(&due), Some("daily"), None, None);
    list(&mut ctx);
    let children = ctx.pending_children(&template);
    assert_eq!(children.len(), 1);

    // `1 delete`, y y: "Deleted 2 tasks." (template and its instance)
    ctx.delete_series(&template).expect("1 delete");
    assert_eq!(ctx.get(&template).core.status, TaskStatus::Deleted);
    assert_eq!(
        ctx.get(&children[0].core.uuid).core.status,
        TaskStatus::Deleted
    );

    // `list`: "No matches."
    assert!(list(&mut ctx).is_empty());
}

// upstream: recurrence.test.py::TestDeletionRecurrence::test_delete_child_with_siblings
#[test]
fn tw_test_delete_child_with_siblings() {
    let mut ctx = TestContext::new();
    // `add one due:eom recur:daily`, `list rc.recurrence.limit:5`
    let due = local_eom();
    let template = ctx.add("one", Some(&due), Some("daily"), None, None);
    ctx.state.config.set("recurrence.limit", "5");
    assert_eq!(count_listed(&mut ctx, "one"), 5);

    // `2 delete`, y y: "Deleted 5 tasks." (the child and its siblings)
    let children = ctx.pending_children(&template);
    ctx.delete_series(&children[0].core.uuid).expect("2 delete");
    for child in &children {
        assert_eq!(ctx.get(&child.core.uuid).core.status, TaskStatus::Deleted);
    }
}

// ==================================================================
// recurrence.test.py :: TestNoDueDate
// ==================================================================

// upstream: recurrence.test.py::TestNoDueDate::test_no_due_date
#[test]
#[ignore = "FAIL: the error text is `Recurring tasks require a due date`; upstream reports \"A recurring task must also have a 'due' date.\""]
fn tw_test_no_due_date() {
    let mut ctx = TestContext::new();
    // `add foo recur:daily`
    let result = ctx.state.add_task(CreateTaskParams {
        description: "foo".into(),
        recurrence: Some("daily".into()),
        ..empty_params()
    });
    let err = result
        .expect_err("recur without due must be rejected")
        .to_string();
    assert!(
        err.contains("A recurring task must also have a 'due' date."),
        "got: {err}"
    );
}

// ==================================================================
// recurrence.test.py :: TestBug932
// ==================================================================

// upstream: recurrence.test.py::TestBug932::test_modify_due_propagate
//
// The first step (`2 modify project:P`, answered y) propagates a child edit
// to the series, which the library has no option for. The second step,
// modifying the template, is ported.
#[test]
#[ignore = "FAIL: ensure_recurrence_instances generates only recurrence.limit instances from the template's due date; Taskwarrior also generates every instance due up to now, so due:yesterday gives instances 2, 3 and 4"]
fn tw_test_bug_932_modify_propagate() {
    let mut ctx = TestContext::new();
    // `add R due:yesterday recur:daily`, `list`
    let due = local_midnight(-1);
    let template = ctx.add("R", Some(&due), Some("daily"), None, None);
    list(&mut ctx);
    let children = ctx.pending_children(&template);
    assert_eq!(children.len(), 3, "instances 2, 3, 4");

    // `1 modify priority:H`, y: every instance gets H.
    ctx.update(
        &template,
        UpdateTaskParams {
            priority: Some("H".to_string()),
            ..empty_update()
        },
    )
    .expect("1 modify priority:H");
    list(&mut ctx);
    for child in ctx.pending_children(&template) {
        assert_eq!(
            child.core.priority.as_deref(),
            Some("H"),
            "{}",
            child.core.uuid
        );
    }
}

// ==================================================================
// recurrence.test.py :: TestBug955
// ==================================================================

/// setUp: `add foo due:now recur:1day`, then `ls` shows "2 tasks" (the
/// instance due now and the next one).
fn bug955_setup(ctx: &mut TestContext) -> String {
    let due = Utc::now().to_rfc3339();
    let template = ctx.add("foo", Some(&due), Some("1day"), None, None);
    assert_eq!(list(ctx).len(), 2, "2 tasks");
    template
}

// upstream: recurrence.test.py::TestBug955::test_no_prompt_for_parent_on_child_delete_confirmation_off
#[test]
#[ignore = "FAIL: `recur:1day` is rejected (`Unsupported recurrence rule: 1day`)"]
fn tw_test_bug_955_child_delete_confirmation_off() {
    let mut ctx = TestContext::new();
    let template = bug955_setup(&mut ctx);
    let mut children = ctx.pending_children(&template);
    children.sort_by(|a, b| a.core.due.cmp(&b.core.due));

    // `2 delete`, "n" to deleting the rest of the series: one task deleted.
    ctx.delete_single(&children[0].core.uuid).expect("2 delete");
    assert_eq!(list(&mut ctx).len(), 1, "1 task");

    // `2 delete`, y y: the remaining instance and the template go.
    ctx.delete_series(&children[1].core.uuid).expect("2 delete");
    let recurring = ctx
        .all_tasks()
        .iter()
        .filter(|t| t.core.status == TaskStatus::Recurring)
        .count();
    assert_eq!(recurring, 0, "`all status:recurring`: No matches");
    assert!(list(&mut ctx).is_empty(), "`ls`: No matches");
}

// upstream: recurrence.test.py::TestBug955::test_no_prompt_for_parent_on_child_delete_confirmation_on
//
// The first `2 delete` is declined at the confirmation prompt ("Deleted 0
// tasks."); declining is not calling the library, so it is not ported.
#[test]
#[ignore = "FAIL: `recur:1day` is rejected (`Unsupported recurrence rule: 1day`)"]
fn tw_test_bug_955_child_delete_confirmation_on() {
    let mut ctx = TestContext::new();
    let template = bug955_setup(&mut ctx);
    let children = ctx.pending_children(&template);

    // `2 delete`, y y: "Deleted 2 tasks".
    ctx.delete_series(&children[0].core.uuid).expect("2 delete");
    for child in &children {
        assert_eq!(ctx.get(&child.core.uuid).core.status, TaskStatus::Deleted);
    }
    let recurring = ctx
        .all_tasks()
        .iter()
        .filter(|t| t.core.status == TaskStatus::Recurring)
        .count();
    assert_eq!(recurring, 0, "`all status:recurring`: No matches");
    assert!(list(&mut ctx).is_empty(), "`ls`: No matches");
}

// ==================================================================
// recurrence.test.py :: TestUpgradeToRecurring
// ==================================================================

// upstream: recurrence.test.py::TestUpgradeToRecurring::test_upgrade
#[test]
fn tw_test_upgrade_to_recurring() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);

    // `1 modify due:tomorrow recur:weekly`
    ctx.update(
        &uuid,
        UpdateTaskParams {
            due: Some(local_midnight(1)),
            recurrence: Some("weekly".to_string()),
            ..empty_update()
        },
    )
    .expect("1 modify due:tomorrow recur:weekly");

    // `_get 1.status`
    assert_eq!(ctx.get(&uuid).core.status, TaskStatus::Recurring);
}

// upstream: upgrade.test.py::TestUpgrade::test_upgrade_to_recurring
#[test]
fn tw_test_upgrade_info_to_recurring() {
    let mut ctx = TestContext::new();
    // `add one`, `1 info`: Status Pending
    let uuid = ctx.add("one", None, None, None, None);
    assert_eq!(ctx.get(&uuid).core.status, TaskStatus::Pending);

    // `1 modify due:tomorrow recur:weekly`, `list`
    ctx.update(
        &uuid,
        UpdateTaskParams {
            due: Some(local_midnight(1)),
            recurrence: Some("weekly".to_string()),
            ..empty_update()
        },
    )
    .expect("1 modify due:tomorrow recur:weekly");
    list(&mut ctx);

    // `1 info`: Status Recurring, Recurrence weekly
    let template = ctx.get(&uuid);
    assert_eq!(template.core.status, TaskStatus::Recurring);
    assert_eq!(template.core.recurrence.as_deref(), Some("weekly"));

    // `2 info`: the generated instance is Pending, Recurrence weekly
    let children = ctx.pending_children(&uuid);
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].core.status, TaskStatus::Pending);
    assert_eq!(children[0].core.recurrence.as_deref(), Some("weekly"));
}

// upstream: recurrence.test.py::TestUpgradeToRecurring::test_failed_upgrade
#[test]
#[ignore = "FAIL: the error text is `Recurring tasks require a due date`; upstream reports \"You cannot specify a recurring task without a due date.\""]
fn tw_test_failed_upgrade_no_due() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);

    // `1 modify recur:weekly`
    let err = ctx
        .update(
            &uuid,
            UpdateTaskParams {
                recurrence: Some("weekly".to_string()),
                ..empty_update()
            },
        )
        .expect_err("recur without due must be rejected")
        .to_string();
    assert!(
        err.contains("You cannot specify a recurring task without a due date."),
        "got: {err}"
    );
}

// n/a: recurrence.test.py::TestRecurrenceNotification::test_notification
//   The CLI's "Creating recurring task instance" notice on stderr.

// ==================================================================
// recurrence.test.py :: TestBug360RemovalError, TestBug360AllowedChanges
// ==================================================================

/// BaseTestBug360 setUp: `add foo due:tomorrow recur:daily`, then `ls`.
/// Returns (template, instance): ids 1 and 2.
fn bug360_setup(ctx: &mut TestContext) -> (String, String) {
    let due = local_midnight(1);
    let template = ctx.add("foo", Some(&due), Some("daily"), None, None);
    list(ctx);
    let children = ctx.pending_children(&template);
    assert_eq!(children.len(), 1);
    (template, children[0].core.uuid.clone())
}

// upstream: recurrence.test.py::TestBug360RemovalError::test_modify_recursive_project
#[test]
fn tw_test_bug_360_modify_recursive_project() {
    let mut ctx = TestContext::new();
    let (template, instance) = bug360_setup(&mut ctx);

    // `1 modify project:bar`, y: "Modified 2 tasks." and no removal error.
    ctx.update(
        &template,
        UpdateTaskParams {
            project: Some("bar".to_string()),
            ..empty_update()
        },
    )
    .expect("1 modify project:bar");
    assert_eq!(ctx.get(&template).core.project.as_deref(), Some("bar"));
    assert_eq!(ctx.get(&instance).core.project.as_deref(), Some("bar"));
}

// upstream: recurrence.test.py::TestBug360RemovalError::test_cannot_remove_recurrence
#[test]
#[ignore = "FAIL: the error text is `You cannot remove the recurrence from a recurring task` without upstream's trailing period"]
fn tw_test_bug_360_cannot_remove_recurrence() {
    let mut ctx = TestContext::new();
    let (_, instance) = bug360_setup(&mut ctx);

    // `2 modify recur:`
    let err = ctx
        .update(
            &instance,
            UpdateTaskParams {
                recurrence: Some(String::new()),
                ..empty_update()
            },
        )
        .expect_err("removing recur from an instance must fail")
        .to_string();
    assert!(
        err.contains("You cannot remove the recurrence from a recurring task."),
        "got: {err}"
    );
}

// upstream: recurrence.test.py::TestBug360RemovalError::test_cannot_remove_due_date
#[test]
#[ignore = "FAIL: the error text is `You cannot remove the due date from a recurring task` without upstream's trailing period"]
fn tw_test_bug_360_cannot_remove_due() {
    let mut ctx = TestContext::new();
    let (_, instance) = bug360_setup(&mut ctx);

    // `2 modify due:`
    let err = ctx
        .update(
            &instance,
            UpdateTaskParams {
                due: Some(String::new()),
                ..empty_update()
            },
        )
        .expect_err("removing due from an instance must fail")
        .to_string();
    assert!(
        err.contains("You cannot remove the due date from a recurring task."),
        "got: {err}"
    );
}

// upstream: recurrence.test.py::TestBug360AllowedChanges::test_allow_modify_due_in_nonrecurring
#[test]
fn tw_test_bug_360_allow_modify_due_in_nonrecurring() {
    let mut ctx = TestContext::new();
    bug360_setup(&mut ctx);
    // setUp: `add nonrecurring due:today`
    let nonrecurring = ctx.add("nonrecurring", Some(&local_midnight(0)), None, None, None);

    // `ls`: "2 tasks"
    assert_eq!(list(&mut ctx).len(), 2);

    // `<id> modify due:`: "Modified 1 task."
    ctx.update(
        &nonrecurring,
        UpdateTaskParams {
            due: Some(String::new()),
            ..empty_update()
        },
    )
    .expect("modify due: on a non-recurring task");
    assert_eq!(ctx.get(&nonrecurring).core.due, None);
}

// ==================================================================
// recurrence.test.py :: TestBug649
// ==================================================================

// upstream: recurrence.test.py::TestBug649::test_delete_recurring_immediately
#[test]
#[ignore = "FAIL: `recur:1week` is rejected (`Unsupported recurrence rule: 1week`)"]
fn tw_test_bug_649_recurring_template_cannot_be_completed() {
    let mut ctx = TestContext::new();
    // `add one due:3d recur:1week`
    let due = (Utc::now() + Duration::days(3)).to_rfc3339();
    let template = ctx.add("one", Some(&due), Some("1week"), None, None);

    // `1 done`: "is neither pending nor waiting", nothing completed.
    let err = ctx
        .done(&template)
        .expect_err("a recurring template cannot be completed")
        .to_string();
    assert!(err.contains("is neither pending nor waiting"), "got: {err}");
    assert_eq!(ctx.get(&template).core.status, TaskStatus::Recurring);
}

// ==================================================================
// recurrence.test.py :: TestBugC001
// ==================================================================

// upstream: recurrence.test.py::TestBugC001::test_id_increment
//
// Upstream only checks that both adds succeed.
#[test]
fn tw_test_bug_c001_consecutive_recurring_adds() {
    let mut ctx = TestContext::new();
    let due = local_midnight(1);
    // `add one due:tomorrow recur:daily`, `add two due:tomorrow recur:daily`
    let one = ctx.add("one", Some(&due), Some("daily"), None, None);
    let two = ctx.add("two", Some(&due), Some("daily"), None, None);
    assert_ne!(one, two);
}

// ==================================================================
// recurrence.test.py :: TestBug839
// ==================================================================

// upstream: recurrence.test.py::TestBug839::test_recurrence_value_mapping
#[test]
fn tw_test_bug_839_legacy_recurrence_value() {
    let mut ctx = TestContext::new();
    let justnow = Utc::now().timestamp() - 120;
    let json = format!(
        r#"{{"description":"one","due":"{justnow}","recur":"1m","status":"recurring","uuid":"ebeeab00-ccf8-464b-8b58-f7f2d606edfb"}}"#
    );
    ctx.import(&json).expect("import -");

    // `list` shows "one" and no "The recurrence value '1m' is not valid."
    let listed = list(&mut ctx);
    assert!(
        listed.iter().any(|t| t.core.description == "one"),
        "listed: {:?}",
        listed
            .iter()
            .map(|t| &t.core.description)
            .collect::<Vec<_>>()
    );
}

// ==================================================================
// recurrence.test.py :: TestPeriod
// ==================================================================

// upstream: recurrence.test.py::TestPeriod::test_recurrence_periods
#[test]
#[ignore = "FAIL: the periods 1day, 1sennight, fortnight and 2q are rejected (`Unsupported recurrence rule`)"]
fn tw_test_period_recurrence_periods() {
    const PERIODS: &[&str] = &[
        "daily",
        "1day",
        "weekly",
        "1sennight",
        "biweekly",
        "fortnight",
        "monthly",
        "quarterly",
        "semiannual",
        "bimonthly",
        "biannual",
        "biyearly",
        "annual",
        "yearly",
        "2d",
        "2w",
        "2mo",
        "2q",
        "2y",
    ];
    let mut ctx = TestContext::new();
    let due = local_midnight(1);
    // `add <period> due:tomorrow recur:<period>` for each period.
    let rejected: Vec<String> = PERIODS
        .iter()
        .filter_map(|period| {
            ctx.state
                .add_task(CreateTaskParams {
                    description: period.to_string(),
                    recurrence: Some(period.to_string()),
                    due: Some(due.clone()),
                    ..empty_params()
                })
                .err()
                .map(|e| format!("{period}: {e}"))
        })
        .collect();
    assert!(rejected.is_empty(), "rejected: {rejected:?}");

    // `list` shows an instance of each.
    let listed = list(&mut ctx);
    for period in PERIODS {
        assert!(
            listed.iter().any(|t| t.core.description == *period),
            "no {period} instance listed"
        );
    }
}

// ==================================================================
// recurrence.test.py :: TestBugAnnual
// ==================================================================

/// Local midnight on 1 January of `year`, as RFC 3339.
fn local_new_year(year: i32) -> String {
    taskchampion::chrono::NaiveDate::from_ymd_opt(year, 1, 1)
        .expect("date")
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_local_timezone(Local)
        .single()
        .expect("unambiguous local midnight")
        .to_rfc3339()
}

// upstream: recurrence.test.py::TestBugAnnual::test_annual_creep
#[test]
#[ignore = "FAIL: the series' until (20150101) has passed, so the library expires it and generates no past-due instances; upstream lists all 16 instances 20000101..20150101"]
fn tw_test_annual_creep() {
    let mut ctx = TestContext::new();
    // `add foo due:20000101 recur:annual until:20150101`
    let due = local_new_year(2000);
    let until = local_new_year(2015);
    ctx.add("foo", Some(&due), Some("annual"), Some(&until), None);

    // `annual` report: status:pending, sorted due+, one instance per year,
    // each on 1 January.
    let mut dues: Vec<_> = list(&mut ctx)
        .iter()
        .filter(|t| t.core.description == "foo")
        .map(|t| {
            parse_iso8601(t.core.due.as_deref().expect("due"))
                .expect("parse")
                .with_timezone(&Local)
                .date_naive()
        })
        .collect();
    dues.sort();
    let expected: Vec<_> = (2000..=2015)
        .map(|year| taskchampion::chrono::NaiveDate::from_ymd_opt(year, 1, 1).expect("date"))
        .collect();
    assert_eq!(dues, expected);
}
