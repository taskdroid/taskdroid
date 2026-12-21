//! filter compatibility tests.
//!
//! Ported from Taskwarrior's `filter.test.py`, `operators.test.py`,
//! `project.test.py`, `tag.test.py`, `uuid.test.py`, `search.test.py`,
//! `tw-262.test.py` and the matching parts of `due.test.py`.
//!
//! Each test asserts the result Taskwarrior asserts for the same task data.
//! CLI-only behaviour (reports, colours, prompts, `task calc`, integer ids) is
//! not translated.

#[allow(unused_imports)]
use super::*;

use taskchampion::Annotation;
use taskchampion::chrono::DateTime;

// n/a: filter.test.py::TestEmptyFilter::*
//   The CLI's empty-filter warning and error for write commands.

// ------------------------------------------------------------------
// Task builder
//
// `task_with` in query_language only understands a handful of fields. The
// upstream scenarios also need annotations, start/entry dates and recurrence,
// so this builder creates the same taskchampion data directly.
// ------------------------------------------------------------------

struct TaskSpec<'a> {
    description: &'a str,
    project: Option<&'a str>,
    priority: Option<&'a str>,
    tags: Vec<&'a str>,
    annotations: Vec<&'a str>,
    due: Option<DateTime<Utc>>,
    wait: Option<DateTime<Utc>>,
    entry: Option<DateTime<Utc>>,
    start: Option<DateTime<Utc>>,
    recur: Option<&'a str>,
    status: TcStatus,
}

fn spec(description: &str) -> TaskSpec<'_> {
    TaskSpec {
        description,
        project: None,
        priority: None,
        tags: vec![],
        annotations: vec![],
        due: None,
        wait: None,
        entry: None,
        start: None,
        recur: None,
        status: TcStatus::Pending,
    }
}

impl<'a> TaskSpec<'a> {
    fn project(mut self, project: &'a str) -> Self {
        self.project = Some(project);
        self
    }

    fn priority(mut self, priority: &'a str) -> Self {
        self.priority = Some(priority);
        self
    }

    fn tag(mut self, tag: &'a str) -> Self {
        self.tags.push(tag);
        self
    }

    fn annotation(mut self, annotation: &'a str) -> Self {
        self.annotations.push(annotation);
        self
    }

    fn due_at(mut self, due: DateTime<Utc>) -> Self {
        self.due = Some(due);
        self
    }

    fn entry_at(mut self, entry: DateTime<Utc>) -> Self {
        self.entry = Some(entry);
        self
    }

    fn start_at(mut self, start: DateTime<Utc>) -> Self {
        self.start = Some(start);
        self
    }

    fn recur(mut self, recur: &'a str) -> Self {
        self.recur = Some(recur);
        self
    }

    fn completed(mut self) -> Self {
        self.status = TcStatus::Completed;
        self
    }

    fn build(self) -> taskchampion::Task {
        use std::str::FromStr;

        let mut replica = Replica::new(Storage::in_memory());
        let mut ops = Operations::new();
        let uuid = Uuid::new_v4();
        let mut task = block_on(replica.create_task(uuid, &mut ops)).unwrap();
        task.set_description(self.description.to_string(), &mut ops)
            .unwrap();
        task.set_status(self.status, &mut ops).unwrap();
        task.set_entry(Some(self.entry.unwrap_or_else(Utc::now)), &mut ops)
            .unwrap();

        if let Some(project) = self.project {
            task.set_value("project", Some(project.to_string()), &mut ops)
                .unwrap();
        }
        if let Some(priority) = self.priority {
            task.set_priority(priority.to_string(), &mut ops).unwrap();
        }
        for tag in self.tags {
            let tag = Tag::from_str(tag).unwrap();
            task.add_tag(&tag, &mut ops).unwrap();
        }
        for (i, annotation) in self.annotations.iter().enumerate() {
            task.add_annotation(
                Annotation {
                    entry: Utc::now() - Duration::seconds(i as i64 + 1),
                    description: (*annotation).to_string(),
                },
                &mut ops,
            )
            .unwrap();
        }
        if let Some(due) = self.due {
            task.set_due(Some(due), &mut ops).unwrap();
        }
        if let Some(wait) = self.wait {
            task.set_wait(Some(wait), &mut ops).unwrap();
        }
        if let Some(start) = self.start {
            task.set_value("start", Some(start.to_rfc3339()), &mut ops)
                .unwrap();
        }
        if let Some(recur) = self.recur {
            task.set_value("recur", Some(recur.to_string()), &mut ops)
                .unwrap();
        }

        block_on(replica.commit_operations(ops)).unwrap();
        block_on(replica.get_task(uuid)).unwrap().unwrap()
    }
}

/// Assert the per-task outcome of one upstream `list` invocation.
fn assert_matches(tasks: &[taskchampion::Task], query: &str, expected: &[bool]) {
    assert_eq!(
        tasks.len(),
        expected.len(),
        "fixture length mismatch for query {query:?}"
    );
    for (i, (task, want)) in tasks.iter().zip(expected.iter()).enumerate() {
        assert_eq!(
            matches_query(task, query),
            *want,
            "task {} ({:?}) for query {query:?}",
            i + 1,
            task.get_description()
        );
    }
}

// ==================================================================
// filter.test.py :: TestFilter
// ==================================================================

/// The seven tasks from TestFilter.setUpClass.
fn test_filter_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("one foo")
            .project("A")
            .priority("H")
            .tag("tag")
            .build(),
        spec("two").project("A").priority("H").build(),
        spec("three").project("A").build(),
        spec("four").priority("H").build(),
        spec("five").tag("tag").build(),
        spec("six foo").build(),
        spec("seven bar foo").priority("L").build(),
    ]
}

// upstream: filter.test.py::TestFilter::test_list
#[test]
fn tw_test_filter_list() {
    let tasks = test_filter_fixture();
    assert_matches(&tasks, "status:pending", &[true; 7]);
}

// upstream: filter.test.py::TestFilter::test_list_projectA
#[test]
fn tw_test_filter_list_project_a() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project:A",
        &[true, true, true, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_priorityH
#[test]
fn tw_test_filter_list_priority_h() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "priority:H",
        &[true, true, false, true, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_priority
#[test]
fn tw_test_filter_list_priority() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "priority:",
        &[false, false, true, false, true, true, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_substring
#[test]
fn tw_test_filter_list_substring() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "/foo/",
        &[true, false, false, false, false, true, true],
    );
}

// upstream: filter.test.py::TestFilter::test_list_double_substring
#[test]
fn tw_test_filter_list_double_substring() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "/foo/ /bar/",
        &[false, false, false, false, false, false, true],
    );
}

// upstream: filter.test.py::TestFilter::test_list_include_tag
#[test]
fn tw_test_filter_list_include_tag() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "+tag",
        &[true, false, false, false, true, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_exclude_tag
#[test]
fn tw_test_filter_list_exclude_tag() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "-tag",
        &[false, true, true, true, false, true, true],
    );
}

// upstream: filter.test.py::TestFilter::test_list_non_existing_tag
#[test]
fn tw_test_filter_list_non_existing_tag() {
    let tasks = test_filter_fixture();
    assert_matches(&tasks, "-missing", &[true; 7]);
}

// upstream: filter.test.py::TestFilter::test_list_mutually_exclusive_tag
#[test]
fn tw_test_filter_list_mutually_exclusive_tag() {
    let tasks = test_filter_fixture();
    assert_matches(&tasks, "+tag -tag", &[false; 7]);
}

// upstream: filter.test.py::TestFilter::test_list_projectA_priorityH
#[test]
fn tw_test_filter_list_project_a_priority_h() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project:A priority:H",
        &[true, true, false, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_projectA_priority
#[test]
fn tw_test_filter_list_project_a_priority() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project:A priority:",
        &[false, false, true, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_projectA_substring
#[test]
fn tw_test_filter_list_project_a_substring() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project:A /foo/",
        &[true, false, false, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_projectA_tag
#[test]
fn tw_test_filter_list_project_a_tag() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project:A +tag",
        &[true, false, false, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_projectA_priorityH_substring
#[test]
fn tw_test_filter_list_project_a_priority_h_substring() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project:A priority:H /foo/",
        &[true, false, false, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_projectA_priorityH_tag
#[test]
fn tw_test_filter_list_project_a_priority_h_tag() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project:A priority:H +tag",
        &[true, false, false, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_projectA_priorityH_substring_tag
#[test]
fn tw_test_filter_list_project_a_priority_h_substring_tag() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project:A priority:H /foo/ +tag",
        &[true, false, false, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_list_projectA_priorityH_substring_tag_substring
#[test]
fn tw_test_filter_list_project_a_priority_h_substring_tag_substring() {
    let tasks = test_filter_fixture();
    assert_matches(&tasks, "project:A priority:H /foo/ +tag /baz/", &[false; 7]);
}

// --- rc.regex:on scenarios -----------------------------------------
//
// The library has no regex mode: `/pattern/` is matched as a literal
// substring and the `~` operator is not parsed. Each test below therefore
// fails when forced.

// upstream: filter.test.py::TestFilter::test_regex_list_project
#[test]
#[ignore = "FAIL: rc.regex is not implemented in query_language; `project ~ '[A-Z]'` parses the `~` operator as a literal text term, so no tasks match"]
fn tw_test_filter_regex_list_project() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project ~ '[A-Z]'",
        &[true, true, true, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_regex_list_project_any
#[test]
#[ignore = "FAIL: rc.regex is not implemented in query_language; `project ~ .` parses the `~` operator as a literal text term, so no tasks match"]
fn tw_test_filter_regex_list_project_any() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "project ~ .",
        &[true, true, true, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilter::test_regex_list_substring
#[test]
#[ignore = "FAIL: rc.regex is not implemented in query_language; `/fo{2}/` is matched as the literal substring `fo{2}`, so six/seven do not match"]
fn tw_test_filter_regex_list_substring() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "/fo{2}/",
        &[true, false, false, false, false, true, true],
    );
}

// upstream: filter.test.py::TestFilter::test_regex_list_double_substring_wildcard
#[test]
#[ignore = "FAIL: rc.regex is not implemented in query_language; `/f../` and `/b../` are matched as literal substrings, so seven does not match"]
fn tw_test_filter_regex_list_double_substring_wildcard() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "/f../ /b../",
        &[false, false, false, false, false, false, true],
    );
}

// upstream: filter.test.py::TestFilter::test_regex_list_substring_startswith
#[test]
#[ignore = "FAIL: rc.regex is not implemented in query_language; `/^s/` is matched as a literal substring, so six/seven do not match"]
fn tw_test_filter_regex_list_substring_startswith() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "/^s/",
        &[false, false, false, false, false, true, true],
    );
}

// upstream: filter.test.py::TestFilter::test_regex_list_substring_wildcard_startswith
#[test]
#[ignore = "FAIL: rc.regex is not implemented in query_language; `/^.i/` is matched as a literal substring, so five/six do not match"]
fn tw_test_filter_regex_list_substring_wildcard_startswith() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "/^.i/",
        &[false, false, false, false, true, true, false],
    );
}

// upstream: filter.test.py::TestFilter::test_regex_list_substring_or
#[test]
#[ignore = "FAIL: rc.regex is not implemented in query_language; `/two|five/` is matched as the literal substring `two|five`, so nothing matches"]
fn tw_test_filter_regex_list_substring_or() {
    let tasks = test_filter_fixture();
    assert_matches(
        &tasks,
        "/two|five/",
        &[false, true, false, false, true, false, false],
    );
}

// ==================================================================
// filter.test.py :: TestFilterDue
// ==================================================================

// upstream: filter.test.py::TestFilterDue::test_due_filter
#[test]
fn tw_test_filter_due_filter() {
    let now = Utc::now();
    let tasks = vec![
        spec("one").due_at(now + Duration::days(3)).build(),
        spec("two").due_at(now + Duration::days(5)).build(),
        spec("three").due_at(now).build(),
    ];

    assert_matches(&tasks, "due:today", &[false, false, true]);
    assert_matches(&tasks, "due.is:today", &[false, false, true]);
}

// ==================================================================
// filter.test.py :: TestBug1110
// ==================================================================

// upstream: filter.test.py::TestBug1110::test_status_is_case_insensitive
#[test]
fn tw_test_filter_bug1110_status_case_insensitive() {
    let task = spec("ToBeCompleted").completed().build();

    assert!(
        matches_query(&task, "status:Completed"),
        "status:Completed should match a completed task"
    );
    assert!(
        matches_query(&task, "status:completed"),
        "status:completed should match a completed task"
    );
}

// ==================================================================
// filter.test.py :: TestBug480A
// ==================================================================

fn at_tag_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("one").tag("ordinary").build(),
        spec("two").tag("@strange").build(),
    ]
}

// upstream: filter.test.py::TestBug480A::test_long_plus_ordinary
#[test]
fn tw_test_filter_bug480a_long_plus_ordinary() {
    let tasks = at_tag_fixture();
    assert_matches(&tasks, "+ordinary", &[true, false]);
}

// upstream: filter.test.py::TestBug480A::test_long_minus_ordinary
#[test]
fn tw_test_filter_bug480a_long_minus_ordinary() {
    let tasks = at_tag_fixture();
    assert_matches(&tasks, "-ordinary", &[false, true]);
}

// upstream: filter.test.py::TestBug480A::test_long_plus_at_strange
#[test]
fn tw_test_filter_bug480a_long_plus_at_strange() {
    let tasks = at_tag_fixture();
    assert_matches(&tasks, "+@strange", &[false, true]);
}

// upstream: filter.test.py::TestBug480A::test_long_minus_at_strange
#[test]
fn tw_test_filter_bug480a_long_minus_at_strange() {
    let tasks = at_tag_fixture();
    assert_matches(&tasks, "-@strange", &[true, false]);
}

// ==================================================================
// filter.test.py :: TestFilterPrefix
// ==================================================================

/// The eight tasks from TestFilterPrefix.setUpClass.
fn filter_prefix_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("one foo")
            .project("foo.uno")
            .priority("H")
            .tag("tag")
            .build(),
        spec("two").project("foo.dos").priority("H").build(),
        spec("three").project("foo.tres").build(),
        spec("four").project("bar.uno").priority("H").build(),
        spec("five").project("bar.dos").tag("tag").build(),
        spec("six foo").project("bar.tres").build(),
        spec("seven bar foo").project("bazuno").build(),
        spec("eight bar foo").project("bazdos").build(),
    ]
}

// upstream: filter.test.py::TestFilterPrefix::test_list_all
#[test]
fn tw_test_filter_prefix_list_all() {
    let tasks = filter_prefix_fixture();
    assert_matches(&tasks, "status:pending", &[true; 8]);
}

// upstream: filter.test.py::TestFilterPrefix::test_list_project_foo
#[test]
fn tw_test_filter_prefix_list_project_foo() {
    let tasks = filter_prefix_fixture();
    assert_matches(
        &tasks,
        "project:foo",
        &[true, true, true, false, false, false, false, false],
    );
}

// upstream: filter.test.py::TestFilterPrefix::test_list_project_not_foo
#[test]
fn tw_test_filter_prefix_list_project_not_foo() {
    let tasks = filter_prefix_fixture();
    assert_matches(
        &tasks,
        "project.not:foo",
        &[false, false, false, true, true, true, true, true],
    );
}

// upstream: filter.test.py::TestFilterPrefix::test_list_project_startswith_bar
#[test]
fn tw_test_filter_prefix_list_project_startswith_bar() {
    let tasks = filter_prefix_fixture();
    assert_matches(
        &tasks,
        "project.startswith:bar",
        &[false, false, false, true, true, true, false, false],
    );
}

// upstream: filter.test.py::TestFilterPrefix::test_list_project_ba
#[test]
#[ignore = "FAIL: Term::Project uses exact-or-dot-child matching (`value == p || value.starts_with(\"p.\")`), not Taskwarrior's plain left-match; `project:ba` therefore misses `bazuno`/`bazdos`"]
fn tw_test_list_project_ba() {
    let tasks = filter_prefix_fixture();
    assert_matches(
        &tasks,
        "project:ba",
        &[false, false, false, true, true, true, true, true],
    );
}

// upstream: filter.test.py::TestFilterPrefix::test_list_description_has_foo
#[test]
fn tw_test_filter_prefix_list_description_has_foo() {
    let tasks = filter_prefix_fixture();
    assert_matches(
        &tasks,
        "description.has:foo",
        &[true, false, false, false, false, true, true, true],
    );
}

// ==================================================================
// filter.test.py :: TestBug480B
// ==================================================================

fn numbered_tag_fixture(prefix: &str) -> Vec<taskchampion::Task> {
    let one = format!("{prefix}1");
    let two = format!("{prefix}2");
    let three = format!("{prefix}3");
    vec![
        spec("one").tag(&one).build(),
        spec("two").tag(&two).build(),
        spec("three").tag(&three).build(),
    ]
}

// upstream: filter.test.py::TestBug480B::test_numbered_tags
#[test]
fn tw_test_filter_bug480b_numbered_tags() {
    let tasks = numbered_tag_fixture("t");
    assert_matches(&tasks, "-t1", &[false, true, true]);
    assert_matches(&tasks, "-t1 -t2", &[false, false, true]);
    assert_matches(&tasks, "-t1 -t2 -t3", &[false, false, false]);
}

// upstream: filter.test.py::TestBug480B::test_numbered_at_tags
#[test]
fn tw_test_filter_bug480b_numbered_at_tags() {
    let tasks = numbered_tag_fixture("@");
    assert_matches(&tasks, "-@1", &[false, true, true]);
    assert_matches(&tasks, "-@1 -@2", &[false, false, true]);
    assert_matches(&tasks, "-@1 -@2 -@3", &[false, false, false]);
}

// upstream: filter.test.py::TestBug480B::test_numbered_at_tags_punctuation
#[test]
fn tw_test_filter_bug480b_numbered_at_tags_punctuation() {
    let tasks = numbered_tag_fixture("@foo.");
    assert_matches(&tasks, "-@foo.1", &[false, true, true]);
    assert_matches(&tasks, "-@foo.1 -@foo.2", &[false, false, true]);
    assert_matches(&tasks, "-@foo.1 -@foo.2 -@foo.3", &[false, false, false]);
}

// ==================================================================
// filter.test.py :: TestBug485
// ==================================================================

// upstream: filter.test.py::TestBug485::test_filter_recur_monthly
#[test]
#[ignore = "FAIL: query_language has no `recur` term; `recur:monthly` falls through to a literal text term and matches nothing"]
fn tw_test_filter_bug485_recur_monthly() {
    let now = Utc::now();
    let tasks = vec![
        spec("one")
            .due_at(now + Duration::days(1))
            .recur("monthly")
            .build(),
        spec("two")
            .due_at(now + Duration::days(1))
            .recur("1month")
            .build(),
    ];
    assert_matches(&tasks, "recur:monthly", &[true, true]);
}

// upstream: filter.test.py::TestBug485::test_filter_recur_1month
#[test]
#[ignore = "FAIL: query_language has no `recur` term; `recur:1month` falls through to a literal text term and matches nothing"]
fn tw_test_filter_bug485_recur_1month() {
    let now = Utc::now();
    let tasks = vec![
        spec("one")
            .due_at(now + Duration::days(1))
            .recur("monthly")
            .build(),
        spec("two")
            .due_at(now + Duration::days(1))
            .recur("1month")
            .build(),
    ];
    assert_matches(&tasks, "recur:1month", &[true, true]);
}

// ==================================================================
// filter.test.py :: TestBug489
// ==================================================================

// upstream: filter.test.py::TestBug489::test_filter_tagless_tasks
#[test]
fn tw_test_filter_bug489_tagless_tasks() {
    let tasks = vec![spec("with").tag("tag").build(), spec("without").build()];
    assert_matches(&tasks, "tags.none:", &[false, true]);
}

// ==================================================================
// filter.test.py :: TestBug1600
// ==================================================================

// upstream: filter.test.py::TestBug1600::test_filter_plus_in_descriptions
#[test]
fn tw_test_filter_bug1600_plus_in_descriptions() {
    let tasks = vec![
        spec("foobar1").build(),
        spec("foobar2").build(),
        spec("foobar+").build(),
    ];
    assert_matches(
        &tasks,
        "description.contains:foobar+",
        &[false, false, true],
    );
}

// upstream: filter.test.py::TestBug1600::test_filter_question_in_descriptions
#[test]
fn tw_test_filter_bug1600_question_in_descriptions() {
    let tasks = vec![spec("foobar1").build(), spec("foo?bar").build()];
    assert_matches(&tasks, "description.contains:foo?bar", &[false, true]);
}

// upstream: filter.test.py::TestBug1600::test_filter_brackets_in_descriptions
#[test]
fn tw_test_filter_bug1600_brackets_in_descriptions() {
    let tasks = vec![spec("[foobar1]").build(), spec("[foobar2]").build()];
    assert_matches(&tasks, "description.contains:[foobar1]", &[true, false]);
}

// ==================================================================
// filter.test.py :: TestHasHasnt
// ==================================================================

// upstream: filter.test.py::TestHasHasnt::test_has_hasnt
#[test]
#[ignore = "FAIL: StrMatch reads only the description field, so `description.has:foo` does not search annotations; upstream matches tasks 5 and 6 whose annotation is `foo`"]
fn tw_test_has_hasnt() {
    let tasks = vec![
        spec("foo").build(),
        spec("foo").annotation("bar").build(),
        spec("foo").annotation("bar").annotation("baz").build(),
        spec("bar").build(),
        spec("bar").annotation("foo").build(),
        spec("bar").annotation("foo").annotation("baz").build(),
        spec("one").annotation("two").annotation("three").build(),
    ];

    assert_matches(
        &tasks,
        "description.has:foo",
        &[true, true, true, false, true, true, false],
    );
    assert_matches(
        &tasks,
        "description.hasnt:foo",
        &[false, false, false, true, false, false, true],
    );
}

// ==================================================================
// filter.test.py :: TestBefore
// ==================================================================

fn before_fixture() -> Vec<taskchampion::Task> {
    let first = Utc.with_ymd_and_hms(2008, 12, 22, 0, 0, 0).unwrap();
    let second = Utc.with_ymd_and_hms(2009, 4, 17, 0, 0, 0).unwrap();
    vec![
        spec("foo").entry_at(first).start_at(first).build(),
        spec("bar").entry_at(second).start_at(second).build(),
    ]
}

// upstream: filter.test.py::TestBefore::test_correctly_recorded_start
#[test]
fn tw_test_filter_before_correctly_recorded_start() {
    let tasks = before_fixture();
    // `_get N.start` prints the recorded start; the library exposes the same
    // value through a task snapshot (in RFC3339 rather than TW's compact form).
    let first = task_snapshot_from_task(tasks[0].clone(), &Taskrc::default());
    let second = task_snapshot_from_task(tasks[1].clone(), &Taskrc::default());
    assert_eq!(
        first.core.start.as_deref(),
        Some("2008-12-22T00:00:00+00:00")
    );
    assert_eq!(
        second.core.start.as_deref(),
        Some("2009-04-17T00:00:00+00:00")
    );
}

// upstream: filter.test.py::TestBefore::test_before_none
#[test]
fn tw_test_filter_before_none() {
    let tasks = before_fixture();
    assert_matches(&tasks, "start.before:2008-12-01", &[false, false]);
}

// upstream: filter.test.py::TestBefore::test_after_none
#[test]
fn tw_test_filter_before_after_none() {
    let tasks = before_fixture();
    assert_matches(&tasks, "start.after:2009-05-01", &[false, false]);
}

// upstream: filter.test.py::TestBefore::test_before_a
#[test]
fn tw_test_filter_before_a() {
    let tasks = before_fixture();
    assert_matches(&tasks, "start.before:2009-01-01", &[true, false]);
}

// upstream: filter.test.py::TestBefore::test_before_b
#[test]
fn tw_test_filter_before_b() {
    let tasks = before_fixture();
    assert_matches(&tasks, "start.before:2009-05-01", &[true, true]);
}

// upstream: filter.test.py::TestBefore::test_after_a
#[test]
fn tw_test_filter_before_after_a() {
    let tasks = before_fixture();
    assert_matches(&tasks, "start.after:2008-12-01", &[true, true]);
}

// upstream: filter.test.py::TestBefore::test_after_b
#[test]
fn tw_test_filter_before_after_b() {
    let tasks = before_fixture();
    assert_matches(&tasks, "start.after:2009-01-01", &[false, true]);
}

// ==================================================================
// filter.test.py :: TestBy
// ==================================================================

// upstream: filter.test.py::TestBy::test_by_eoy_includes_eoy
#[test]
fn tw_test_filter_by_eoy_includes_eoy() {
    let eoy = Utc
        .with_ymd_and_hms(Utc::now().year(), 12, 31, 23, 59, 59)
        .unwrap();
    let task = spec("zero").due_at(eoy).build();
    assert!(matches_query(&task, "due.by:eoy"));
}

// upstream: filter.test.py::TestBy::test_by_tomorrow_includes_tomorrow
#[test]
fn tw_test_filter_by_tomorrow_includes_tomorrow() {
    let tomorrow = today_midnight(Utc::now()) + Duration::days(1);
    let task = spec("zero").due_at(tomorrow).build();
    assert!(matches_query(&task, "due.by:tomorrow"));
}

// upstream: filter.test.py::TestBy::test_by_yesterday_does_not_include_today
#[test]
fn tw_test_filter_by_yesterday_does_not_include_today() {
    let task = spec("zero").build();
    assert!(!matches_query(&task, "entry.by:yesterday"));
}

// ==================================================================
// filter.test.py :: Test1424
// ==================================================================

// upstream: filter.test.py::Test1424::test_1824_days
#[test]
#[ignore = "FAIL: add_task parses due with parse_iso8601, which accepts absolute dates only, so `due:1824d` is rejected as an invalid date"]
fn tw_test_filter_1424_days_1824() {
    let mut ctx = TestContext::new();
    let result = ctx.state.add_task(CreateTaskParams {
        description: "foo".to_string(),
        due: Some("1824d".to_string()),
        ..empty_params()
    });
    let uuid = result.expect("upstream accepts due:1824d");
    let due = ctx.get(&uuid).core.due.expect("task has a due date");
    let expected = Utc::now() + Duration::days(1824);
    assert_eq!(
        due[..4].parse::<i32>().unwrap(),
        expected.year(),
        "due year for due:1824d"
    );
}

// upstream: filter.test.py::Test1424::test_3648_days
#[test]
#[ignore = "FAIL: add_task parses due with parse_iso8601, which accepts absolute dates only, so `due:3648d` is rejected as an invalid date"]
fn tw_test_filter_1424_days_3648() {
    let mut ctx = TestContext::new();
    let result = ctx.state.add_task(CreateTaskParams {
        description: "foo".to_string(),
        due: Some("3648d".to_string()),
        ..empty_params()
    });
    let uuid = result.expect("upstream accepts due:3648d");
    let due = ctx.get(&uuid).core.due.expect("task has a due date");
    let expected = Utc::now() + Duration::days(3648);
    assert_eq!(
        due[..4].parse::<i32>().unwrap(),
        expected.year(),
        "due year for due:3648d"
    );
}

// ==================================================================
// filter.test.py :: Test1452
// ==================================================================

// upstream: filter.test.py::Test1452::test_get_task_by_uuid_with_prefix
#[test]
fn tw_test_filter_1452_get_task_by_uuid_with_prefix() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("task", None, None, None, None);
    let task = stored_task(&mut ctx, &uuid);

    assert!(
        matches_query(&task, &format!("uuid:{uuid}")),
        "uuid:<uuid> should select the task"
    );
}

// upstream: filter.test.py::Test1452::test_get_task_by_uuid_without_prefix
#[test]
fn tw_test_filter_1452_get_task_by_uuid_without_prefix() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("task", None, None, None, None);
    let task = stored_task(&mut ctx, &uuid);

    assert!(
        matches_query(&task, &uuid),
        "a bare uuid should select the task"
    );
}

// ==================================================================
// filter.test.py :: TestBug1456
// ==================================================================

// upstream: filter.test.py::TestBug1456::test_quoted_expressions
#[test]
fn tw_test_filter_bug1456_quoted_expressions() {
    let tasks = vec![
        spec("zero").build(),
        spec("one").build(),
        spec("two").build(),
    ];
    assert_matches(&tasks, "/one/ or /two/", &[false, true, true]);
}

// ==================================================================
// filter.test.py :: TestRange
// ==================================================================

// upstream: filter.test.py::TestRange::test_date_range
#[test]
fn tw_test_filter_date_range() {
    let tasks = vec![
        spec("one")
            .due_at(Utc.with_ymd_and_hms(2009, 8, 1, 0, 0, 0).unwrap())
            .build(),
        spec("two")
            .due_at(Utc.with_ymd_and_hms(2009, 8, 3, 0, 0, 0).unwrap())
            .build(),
        spec("three")
            .due_at(Utc.with_ymd_and_hms(2009, 8, 5, 0, 0, 0).unwrap())
            .build(),
    ];
    assert_matches(
        &tasks,
        "due.after:2009-08-02 due.before:2009-08-05",
        &[false, true, false],
    );
}

// ==================================================================
// filter.test.py :: TestBug1656
// ==================================================================

// upstream: filter.test.py::TestBug1656::test_report_filter_parenthesized
#[test]
fn tw_test_filter_report_filter_parenthesized() {
    let tasks = vec![
        spec("task1").tag("work").completed().build(),
        spec("task2").tag("work").build(),
    ];
    // `next` applies `status:pending` in addition to the user's OR filter.
    assert_matches(
        &tasks,
        "status:pending and (+home or +work)",
        &[false, true],
    );
}

// ==================================================================
// filter.test.py :: Test1468
// ==================================================================

// upstream: filter.test.py::Test1468::test_single_attribute_filter
#[test]
fn tw_test_filter_1468_single_attribute_filter() {
    let tasks = vec![
        spec("buy milk").project("home").build(),
        spec("mow the lawn").project("home").build(),
    ];
    assert_matches(&tasks, "project:home", &[true, true]);
}

// upstream: filter.test.py::Test1468::test_attribute_and_search_filter
#[test]
fn tw_test_filter_1468_attribute_and_search_filter() {
    let tasks = vec![
        spec("buy milk").project("home").build(),
        spec("mow the lawn").project("home").build(),
    ];
    assert_matches(&tasks, "project:home /lawn/", &[false, true]);
}

// ==================================================================
// filter.test.py :: TestBug1521
// ==================================================================

fn project_work_home_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("one").project("WORK").build(),
        spec("two").project("HOME").build(),
    ]
}

// upstream: filter.test.py::TestBug1521::test_project_inequality
#[test]
fn tw_test_filter_bug1521_project_inequality() {
    let tasks = project_work_home_fixture();
    assert_matches(&tasks, "project.not:WORK", &[false, true]);
}

// upstream: filter.test.py::TestBug1521::test_project_not_equal
#[test]
fn tw_test_filter_bug1521_project_not_equal() {
    let tasks = project_work_home_fixture();
    assert_matches(&tasks, "project != WORK", &[false, true]);
}

// ==================================================================
// filter.test.py :: TestBug1630
// ==================================================================

fn duration_fixture() -> Vec<taskchampion::Task> {
    let now = Utc::now();
    vec![
        spec("zero").build(),
        spec("one").due_at(now + Duration::days(7)).build(),
        spec("two").due_at(now + Duration::days(10)).build(),
    ]
}

// upstream: filter.test.py::TestBug1630::test_attribute_modifier_with_duration
#[test]
fn tw_test_filter_bug1630_attribute_modifier_with_duration() {
    let tasks = duration_fixture();
    assert_matches(&tasks, "due.before:9d", &[false, true, false]);
}

// upstream: filter.test.py::TestBug1630::test_attribute_no_modifier_with_duration
#[test]
fn tw_test_filter_bug1630_attribute_no_modifier_with_duration() {
    let tasks = duration_fixture();
    assert_matches(&tasks, "due:7d", &[false, true, false]);
}

// ==================================================================
// filter.test.py :: TestBug1915
// ==================================================================

// not ported: filter.test.py::TestBug1915::{test_complex_and_or_query_variant_three,
//      test_complex_and_or_query_variant_four,
//      test_complex_and_or_query_variant_eight}
//   Upstream expectedFailure.

fn and_or_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("thingA").project("A").build(),
        spec("thingB").project("B").build(),
        spec("thingC").project("C").build(),
    ]
}

// upstream: filter.test.py::TestBug1915::test_complex_and_or_query_variant_one
#[test]
fn tw_test_filter_bug1915_variant_one() {
    let tasks = and_or_fixture();
    assert_matches(
        &tasks,
        "(project:A or project:B) and status:pending",
        &[true, true, false],
    );
}

// upstream: filter.test.py::TestBug1915::test_complex_and_or_query_variant_two
#[test]
fn tw_test_filter_bug1915_variant_two() {
    let tasks = and_or_fixture();
    assert_matches(
        &tasks,
        "( project:A or project:B ) and status:pending",
        &[true, true, false],
    );
}

// upstream: filter.test.py::TestBug1915::test_complex_and_or_query_variant_five
#[test]
fn tw_test_filter_bug1915_variant_five() {
    let tasks = and_or_fixture();
    assert_matches(
        &tasks,
        "status:pending and (project:A or project:B)",
        &[true, true, false],
    );
}

// upstream: filter.test.py::TestBug1915::test_complex_and_or_query_variant_six
#[test]
fn tw_test_filter_bug1915_variant_six() {
    let tasks = and_or_fixture();
    assert_matches(
        &tasks,
        "status:pending and ( project:A or project:B )",
        &[true, true, false],
    );
}

// upstream: filter.test.py::TestBug1915::test_complex_and_or_query_variant_seven
#[test]
fn tw_test_filter_bug1915_variant_seven() {
    let tasks = and_or_fixture();
    assert_matches(
        &tasks,
        "status:pending and ( project:A or project:B )",
        &[true, true, false],
    );
}

// ==================================================================
// filter.test.py :: Test2577
// ==================================================================

// upstream: filter.test.py::Test2577::test_filtering_for_datetime_like
#[test]
fn tw_test_filter_2577_datetime_like_project() {
    let tasks = vec![
        spec("one").project("sat").build(),
        spec("two").project("whatever").build(),
    ];
    assert_matches(&tasks, "pro:sat", &[true, false]);
}

// ==================================================================
// operators.test.py :: TestOperatorsIdentity
// ==================================================================

/// The four tasks from TestOperatorsIdentity.setUpClass.
fn identity_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("one").project("A").priority("H").build(),
        spec("two").project("A").build(),
        spec("three").priority("H").build(),
        spec("four").build(),
    ]
}

// upstream: operators.test.py::TestOperatorsIdentity::test_implicit_and
#[test]
fn tw_test_operators_identity_implicit_and() {
    let tasks = identity_fixture();
    assert_matches(&tasks, "project:A priority:H", &[true, false, false, false]);
}

// upstream: operators.test.py::TestOperatorsIdentity::test_explicit_and
#[test]
fn tw_test_operators_identity_explicit_and() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A and priority:H",
        &[true, false, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_and_not
#[test]
fn tw_test_operators_identity_and_not() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A and priority.not:H",
        &[false, true, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_implicit_and_equal
#[test]
fn tw_test_operators_identity_implicit_and_equal() {
    let tasks = identity_fixture();
    assert_matches(&tasks, "project:A priority:H", &[true, false, false, false]);
}

// upstream: operators.test.py::TestOperatorsIdentity::test_explicit_and_equal
#[test]
fn tw_test_operators_identity_explicit_and_equal() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A and priority:H",
        &[true, false, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_and_not_equal
#[test]
fn tw_test_operators_identity_and_not_equal() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A and priority.not:H",
        &[false, true, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_colon_or_colon
#[test]
fn tw_test_operators_identity_colon_or_colon() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A or priority:H",
        &[true, true, true, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_colon_or_equal
#[test]
fn tw_test_operators_identity_colon_or_equal() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A or priority=H",
        &[true, true, true, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_equal_or_colon
#[test]
fn tw_test_operators_identity_equal_or_colon() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project=A or priority:H",
        &[true, true, true, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_equal_or_equal
#[test]
fn tw_test_operators_identity_equal_or_equal() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project=A or priority=H",
        &[true, true, true, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_colon_or_not_colon
#[test]
fn tw_test_operators_identity_colon_or_not_colon() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A or priority.not:H",
        &[true, true, false, true],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_colon_xor_colon
#[test]
fn tw_test_operators_identity_colon_xor_colon() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A xor priority:H",
        &[false, true, true, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_colon_xor_equal
#[test]
fn tw_test_operators_identity_colon_xor_equal() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A xor priority=H",
        &[false, true, true, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_equal_xor_colon
#[test]
fn tw_test_operators_identity_equal_xor_colon() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project=A xor priority:H",
        &[false, true, true, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_equal_xor_equal
#[test]
fn tw_test_operators_identity_equal_xor_equal() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project=A xor priority=H",
        &[false, true, true, false],
    );
}

// upstream: operators.test.py::TestOperatorsIdentity::test_colon_xor_not_colon
#[test]
fn tw_test_operators_identity_colon_xor_not_colon() {
    let tasks = identity_fixture();
    assert_matches(
        &tasks,
        "project:A xor priority.not:H",
        &[true, false, false, true],
    );
}

// ==================================================================
// operators.test.py :: TestOperatorsQuantity
// ==================================================================

/// The five tasks from TestOperatorsQuantity.setUpClass.
fn quantity_fixture() -> Vec<taskchampion::Task> {
    let now = Utc::now();
    vec![
        spec("one")
            .due_at(now - Duration::days(1))
            .priority("H")
            .build(),
        spec("two")
            .due_at(now + Duration::days(1))
            .priority("M")
            .build(),
        spec("three").priority("L").build(),
        spec("four").build(),
        spec("five").due_at(now).build(),
    ]
}

// upstream: operators.test.py::TestOperatorsQuantity::test_due_after
#[test]
fn tw_test_operators_quantity_due_after() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "due.after:today",
        &[false, true, false, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_due_greater
#[test]
fn tw_test_operators_quantity_due_greater() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "due > today", &[false, true, false, false, false]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_priority_above
#[test]
fn tw_test_operators_quantity_priority_above() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "priority.above:M",
        &[true, false, false, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_priority_greater
#[test]
fn tw_test_operators_quantity_priority_greater() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "priority > M", &[true, false, false, false, false]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_description_greater
#[test]
fn tw_test_operators_quantity_description_greater() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "description > o", &[true, true, true, false, false]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_urgency_greater
#[test]
#[ignore = "FAIL: read_attribute(\"urgency\") is empty and matches_query never computes urgency, so `urgency > 10.0` compares \"\" lexicographically and matches nothing"]
fn tw_test_operators_quantity_urgency_greater() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "urgency > 10.0", &[true, true, false, false, false]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_urgency_over
#[test]
#[ignore = "FAIL: query_language has no urgency.over term; it falls through to a literal text term and matches nothing"]
fn tw_test_operators_quantity_urgency_over() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "urgency.over:10.0",
        &[true, true, false, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_due_before
#[test]
fn tw_test_operators_quantity_due_before() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "due.before:today",
        &[true, false, false, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_due_smaller
#[test]
fn tw_test_operators_quantity_due_smaller() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "due < today", &[true, false, false, false, false]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_priority_below
#[test]
fn tw_test_operators_quantity_priority_below() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "priority.below:M",
        &[false, false, true, true, true],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_priority_smaller
#[test]
fn tw_test_operators_quantity_priority_smaller() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "priority < M", &[false, false, true, true, true]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_description_smaller
#[test]
fn tw_test_operators_quantity_description_smaller() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "description < o",
        &[false, false, false, true, true],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_urgency_smaller
#[test]
#[ignore = "FAIL: read_attribute(\"urgency\") is empty and matches_query never computes urgency, so `urgency < 10.0` compares \"\" lexicographically and matches every task"]
fn tw_test_operators_quantity_urgency_smaller() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "urgency < 10.0", &[false, false, true, true, true]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_urgency_under
#[test]
#[ignore = "FAIL: query_language has no urgency.under term; it falls through to a literal text term and matches nothing"]
fn tw_test_operators_quantity_urgency_under() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "urgency.under:10.0",
        &[false, false, true, true, true],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_due_greater_equal
#[test]
fn tw_test_operators_quantity_due_greater_equal() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "due >= today", &[false, true, false, false, true]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_priority_greater_equal
#[test]
fn tw_test_operators_quantity_priority_greater_equal() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "priority >= M", &[true, true, false, false, false]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_description_greater_equal
#[test]
fn tw_test_operators_quantity_description_greater_equal() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "description >= o",
        &[true, true, true, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_urgency_greater_equal
#[test]
#[ignore = "FAIL: read_attribute(\"urgency\") is empty and matches_query never computes urgency, so `urgency >= 10.0` compares \"\" lexicographically and matches nothing"]
fn tw_test_operators_quantity_urgency_greater_equal() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "urgency >= 10.0",
        &[true, true, false, false, false],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_due_smaller_equal
#[test]
fn tw_test_operators_quantity_due_smaller_equal() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "due <= today", &[true, false, false, false, true]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_priority_smaller_equal
#[test]
fn tw_test_operators_quantity_priority_smaller_equal() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "priority <= M", &[false, true, true, true, true]);
}

// upstream: operators.test.py::TestOperatorsQuantity::test_description_smaller_equal
#[test]
fn tw_test_operators_quantity_description_smaller_equal() {
    let tasks = quantity_fixture();
    assert_matches(
        &tasks,
        "description <= o",
        &[false, false, false, true, true],
    );
}

// upstream: operators.test.py::TestOperatorsQuantity::test_urgency_smaller_equal
#[test]
#[ignore = "FAIL: read_attribute(\"urgency\") is empty and matches_query never computes urgency, so `urgency <= 10.0` compares \"\" lexicographically and matches every task"]
fn tw_test_operators_quantity_urgency_smaller_equal() {
    let tasks = quantity_fixture();
    assert_matches(&tasks, "urgency <= 10.0", &[false, false, true, true, true]);
}

// ==================================================================
// project.test.py :: TestProjects (filter-owned parts)
// ==================================================================

// n/a: project.test.py::TestProjects::{test_project_summary_count,
//      test_project_progress, test_project_indentation,
//      test_project_indentation_in_summary, test_project_helper},
//      project.test.py::TestBug605::*, project.test.py::TestBug899::*,
//      project.test.py::TestBug1904::*
//   Project reports, the `_projects` helper and "N% complete" feedback.

// upstream: project.test.py::TestProjects::test_project_spaces
#[test]
fn tw_test_project_with_spaces() {
    let task = spec("hello").project("foo bar").build();
    assert!(
        matches_query(&task, "project:\"foo bar\""),
        "project:\"foo bar\" should match a project with spaces"
    );
}

// upstream: project.test.py::TestProjects::test_project_someday_filter
#[test]
fn tw_test_project_someday_filter() {
    let task = spec("hello").project("someday").build();
    assert!(
        matches_query(&task, "pro:someday"),
        "pro:someday should filter as a project name, not a date"
    );
}

// upstream: project.test.py::TestBug1430::test_project_names_with_dots
#[test]
fn tw_test_project_names_with_dots() {
    let mut ctx = TestContext::new();
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "foo".to_string(),
            project: Some("home.garden".to_string()),
            ..empty_params()
        })
        .unwrap();
    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("home.garden"));
}

// upstream: project.test.py::TestBug1430::test_project_names_with_slashes
#[test]
fn tw_test_project_names_with_slashes() {
    let mut ctx = TestContext::new();
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "foo".to_string(),
            project: Some("home/garden".to_string()),
            ..empty_params()
        })
        .unwrap();
    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("home/garden"));
}

// upstream: project.test.py::TestBug1627::test_project_eval
#[test]
fn tw_test_project_eval_mon_is_not_a_date() {
    let mut ctx = TestContext::new();
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "foo".to_string(),
            project: Some("mon".to_string()),
            ..empty_params()
        })
        .unwrap();
    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("mon"));
}

// upstream: project.test.py::TestBug1900::test_project_eval
#[test]
fn tw_test_project_eval_dashes() {
    let mut ctx = TestContext::new();
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "foo".to_string(),
            project: Some("doo-bee".to_string()),
            ..empty_params()
        })
        .unwrap();
    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("doo-bee"));
}

// ==================================================================
// project.test.py :: TestSubprojects
// ==================================================================

fn subproject_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("abc").project("abc").build(),
        spec("ab").project("ab").build(),
        spec("a").project("a").build(),
        spec("b").project("b").build(),
    ]
}

// upstream: project.test.py::TestSubprojects::test_project_exact1
// upstream: project.test.py::TestSubprojects::test_project_exact3
#[test]
fn tw_test_project_exact_match() {
    let tasks = subproject_fixture();
    assert_matches(&tasks, "project:b", &[false, false, false, true]);
    assert_matches(&tasks, "project:abc", &[true, false, false, false]);
}

// upstream: project.test.py::TestSubprojects::test_project_top1
// upstream: project.test.py::TestSubprojects::test_project_top2
#[test]
#[ignore = "FAIL: Term::Project matches only an exact project or a dot-delimited child, not Taskwarrior's plain left-match; `project:a` misses `ab`/`abc` and `project:ab` misses `abc`"]
fn tw_test_project_hierarchy_prefix() {
    let tasks = subproject_fixture();
    assert_matches(&tasks, "project:a", &[true, true, true, false]);
    assert_matches(&tasks, "project:ab", &[true, true, false, false]);
}

// upstream: project.test.py::TestSubprojects::test_project_mismatch4
#[test]
fn tw_test_project_mismatch4() {
    let tasks = subproject_fixture();
    assert_matches(&tasks, "project:abcd", &[false, false, false, false]);
}

// ==================================================================
// project.test.py :: TestBug299
// ==================================================================

fn bug299_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("foo").project("one").build(),
        spec("faz").project("ones").build(),
        spec("boo").project("phone").build(),
        spec("too").project("bones").build(),
        spec("bar").project("two").build(),
        spec("baz").project("three").build(),
    ]
}

// upstream: project.test.py::TestBug299::test_project_exclusion_isnt
#[test]
#[ignore = "FAIL: parse_term splits `pro.isnt` into base key `pro` without canonicalising it, and read_attribute(\"pro\") is empty, so `pro.isnt:two` always matches; the `two` project is never excluded"]
fn tw_test_project_exclusion_isnt() {
    let tasks = bug299_fixture();
    assert_matches(
        &tasks,
        "project.isnt:one pro.isnt:two",
        &[false, true, true, true, false, true],
    );
}

// upstream: project.test.py::TestBug299::test_project_exclusion_hasnt
#[test]
#[ignore = "FAIL: parse_term splits `pro.hasnt` into base key `pro` without canonicalising it, and read_attribute(\"pro\") is empty, so `pro.hasnt:two` always matches; the `two` project is never excluded"]
fn tw_test_project_exclusion_hasnt() {
    let tasks = bug299_fixture();
    assert_matches(
        &tasks,
        "project.hasnt:one pro.hasnt:two",
        &[false, false, false, false, false, true],
    );
}

// ==================================================================
// project.test.py :: TestBug835
// ==================================================================

// upstream: project.test.py::TestBug835::test_project_hierarchy_filter
#[test]
fn tw_test_project_bug835_hierarchy_parentheses() {
    let task = spec("one").project("main.subproject").build();
    assert!(
        matches_query(&task, "pro:main.subproject"),
        "pro:main.subproject should match the project"
    );
    assert!(
        matches_query(&task, "(pro:main.subproject)"),
        "parenthesised project filter should match the project"
    );
}

// ==================================================================
// project.test.py :: TestBug906
// ==================================================================

fn bug906_fixture() -> Vec<taskchampion::Task> {
    vec![
        spec("zero").build(),
        spec("one").project("a.b").build(),
        spec("two").project("a").build(),
    ]
}

// upstream: project.test.py::TestBug906::test_project_hierarchy_filter
#[test]
fn tw_test_project_bug906_hierarchy_filter() {
    let tasks = bug906_fixture();
    assert_matches(&tasks, "pro:a", &[false, true, true]);
    assert_matches(&tasks, "pro:a.b", &[false, true, false]);
    assert_matches(&tasks, "pro.not:a", &[true, false, false]);
    assert_matches(&tasks, "pro.not:a.b", &[true, false, true]);
}

// ==================================================================
// project.test.py :: TestBug856
// ==================================================================

// upstream: project.test.py::TestBug856::test_project_hierarchy_filter
#[test]
#[ignore = "FAIL: `project:` / `project:''` parse to Term::Project(\"\"), which returns false for an unassigned task; Taskwarrior treats an empty project value as project.none"]
fn tw_test_project_bug856_none() {
    let tasks = vec![
        spec("assigned").project("X").build(),
        spec("floating").build(),
    ];
    assert_matches(&tasks, "project:", &[false, true]);
    assert_matches(&tasks, "project:''", &[false, true]);
    assert_matches(&tasks, "project.none:", &[false, true]);
}

// ==================================================================
// project.test.py :: TestBug1511
// ==================================================================

// upstream: project.test.py::TestBug1511::test_project_hierarchy_filter
#[test]
fn tw_test_project_bug1511_hyphenated() {
    let tasks = vec![
        spec("zero").build(),
        spec("one").project("two-three").build(),
    ];
    assert_matches(&tasks, "project:two-three", &[false, true]);
}

// ==================================================================
// project.test.py :: TestBug1455
// ==================================================================

// upstream: project.test.py::TestBug1455::test_project_hierarchy_filter
#[test]
#[ignore = "FAIL: the tokenizer treats `)` as a structural token, so `project:two)` becomes project:two plus a stray group close and never matches the project named `two)`"]
fn tw_test_project_with_parenthesis() {
    let tasks = vec![spec("zero").build(), spec("one").project("two)").build()];
    assert_matches(&tasks, "project:two)", &[false, true]);
}

// ==================================================================
// project.test.py :: TestBug1617
// ==================================================================

// upstream: project.test.py::TestBug1617::test_multi_word_project
#[test]
fn tw_test_project_bug1617_multi_word() {
    let tasks = vec![
        spec("one").build(),
        spec("two").project("three four").build(),
    ];
    assert_matches(&tasks, "project:'three four'", &[false, true]);
}

// ==================================================================
// tag.test.py :: TestBug818
// ==================================================================

// upstream: tag.test.py::TestBug818::test_tag_filter_partial_match
#[test]
#[ignore = "FAIL: Term::Tag uses substring `contains`, so `+anna` matches the tag `hannah`; upstream asserts it does not"]
fn tw_test_tag_partial_match() {
    let tasks = vec![
        spec("one").tag("hannah").tag("anna").build(),
        spec("two").tag("anna").tag("hannah").build(),
        spec("three").tag("hannah").build(),
        spec("four").tag("anna").build(),
    ];
    assert_matches(&tasks, "+hannah", &[true, true, true, false]);
    assert_matches(&tasks, "+anna", &[true, true, false, true]);
}

// ==================================================================
// search.test.py
// ==================================================================

// upstream: search.test.py::TestSearch::test_plain_arg
#[test]
fn tw_test_search_plain_arg() {
    let tasks = vec![spec("one").build(), spec("two").build()];
    assert_matches(&tasks, "one", &[true, false]);
}

// upstream: search.test.py::TestSearch::test_plain_arg_annotation
#[test]
fn tw_test_search_plain_arg_annotation() {
    let tasks = vec![spec("one").annotation("anno").build(), spec("two").build()];
    assert_matches(&tasks, "ann", &[true, false]);
}

// upstream: search.test.py::TestSearch::test_plain_arg_after_cmd
#[test]
fn tw_test_search_plain_arg_after_cmd() {
    let tasks = vec![spec("one").build(), spec("two").build()];
    assert_matches(&tasks, "one", &[true, false]);
}

/// One description from Test1418: the task can be found both by a plain
/// search term and by a `/pattern/` search for the same text.
fn assert_description_searchable(description: &str, pattern: &str) {
    let task = spec(description).build();
    assert!(
        matches_query(&task, description),
        "plain search should find description {description:?}"
    );
    assert!(
        matches_query(&task, pattern),
        "pattern {pattern:?} should find description {description:?}"
    );
}

// upstream: search.test.py::Test1418::test_slash_in_description
#[test]
#[ignore = "FAIL: the tokenizer closes /.../ at the escaped slash, so upstream's `/foo\\//` becomes pattern `foo\\` plus a stray `/` term and never matches `foo/`"]
fn tw_test_search_1418_slash_in_description() {
    assert_description_searchable("foo/", "/foo\\//");
}

// upstream: search.test.py::Test1418::test_minus_in_description
#[test]
fn tw_test_search_1418_minus_in_description() {
    assert_description_searchable("foo-", "/foo-/");
}

// upstream: search.test.py::Test1418::test_plus_in_description
#[test]
fn tw_test_search_1418_plus_in_description() {
    assert_description_searchable("foo+", "/foo+/");
}

// upstream: search.test.py::Test1418::test_explicit_slash_in_description
#[test]
#[ignore = "FAIL: the tokenizer closes /.../ at the escaped slash, so upstream's `/foo\\//` becomes pattern `foo\\` plus a stray `/` term and never matches `foo/`"]
fn tw_test_search_1418_explicit_slash_in_description() {
    assert_description_searchable("foo/", "/foo\\//");
}

// upstream: search.test.py::Test1418::test_explicit_minus_in_description
#[test]
fn tw_test_search_1418_explicit_minus_in_description() {
    assert_description_searchable("foo-", "/foo-/");
}

// upstream: search.test.py::Test1418::test_explicit_plus_in_description
#[test]
fn tw_test_search_1418_explicit_plus_in_description() {
    assert_description_searchable("foo+", "/foo+/");
}

// upstream: search.test.py::Test1418::test_slash_plus_in_description
#[test]
#[ignore = "FAIL: the matcher treats `\\+` in `/foo\\+/` as a literal backslash, so the pattern cannot match `foo+`; upstream escapes the regex quantifier"]
fn tw_test_search_1418_slash_plus_in_description() {
    assert_description_searchable("foo+", "/foo\\+/");
}

// upstream: search.test.py::TestBug1472::test_startswith_regex
#[test]
fn tw_test_search_bug1472_startswith_regex() {
    let tasks = vec![spec("A to Z").build(), spec("Z to A").build()];
    assert_matches(&tasks, "description.startswith:A", &[true, false]);
}

// upstream: search.test.py::TestBug1472::test_endswith_regex
#[test]
fn tw_test_search_bug1472_endswith_regex() {
    let tasks = vec![spec("A to Z").build(), spec("Z to A").build()];
    assert_matches(&tasks, "description.endswith:Z", &[true, false]);
}

// upstream: search.test.py::TestBug1472::test_startswith_no_regex
#[test]
fn tw_test_search_bug1472_startswith_no_regex() {
    let tasks = vec![spec("A to Z").build(), spec("Z to A").build()];
    assert_matches(&tasks, "description.startswith:A", &[true, false]);
}

// upstream: search.test.py::TestBug1472::test_endswith_no_regex
#[test]
fn tw_test_search_bug1472_endswith_no_regex() {
    let tasks = vec![spec("A to Z").build(), spec("Z to A").build()];
    assert_matches(&tasks, "description.endswith:Z", &[true, false]);
}

fn umlaut_fixture() -> Vec<taskchampion::Task> {
    vec![spec("foo").build(), spec("neue Badmöbel kaufen").build()]
}

// upstream: search.test.py::Test1469::test_implicit_search_sensitive_regex
#[test]
fn tw_test_search_1469_implicit_search_sensitive_regex() {
    let tasks = umlaut_fixture();
    assert_matches(&tasks, "/möbel/", &[false, true]);
}

// upstream: search.test.py::Test1469::test_implicit_search_sensitive_noregex
#[test]
fn tw_test_search_1469_implicit_search_sensitive_noregex() {
    let tasks = umlaut_fixture();
    assert_matches(&tasks, "/möbel/", &[false, true]);
}

// upstream: search.test.py::Test1469::test_implicit_search_insensitive_regex
#[test]
fn tw_test_search_1469_implicit_search_insensitive_regex() {
    let tasks = umlaut_fixture();
    assert_matches(&tasks, "/möbel/", &[false, true]);
}

// upstream: search.test.py::Test1469::test_implicit_search_insensitive_noregex
#[test]
fn tw_test_search_1469_implicit_search_insensitive_noregex() {
    let tasks = umlaut_fixture();
    assert_matches(&tasks, "/möbel/", &[false, true]);
}

// upstream: search.test.py::Test1469::test_explicit_search_sensitive_regex
#[test]
fn tw_test_search_1469_explicit_search_sensitive_regex() {
    let tasks = umlaut_fixture();
    assert_matches(&tasks, "/möbel/", &[false, true]);
}

// upstream: search.test.py::Test1469::test_explicit_search_sensitive_noregex
#[test]
fn tw_test_search_1469_explicit_search_sensitive_noregex() {
    let tasks = umlaut_fixture();
    assert_matches(&tasks, "/möbel/", &[false, true]);
}

// upstream: search.test.py::Test1469::test_explicit_search_insensitive_regex
#[test]
fn tw_test_search_1469_explicit_search_insensitive_regex() {
    let tasks = umlaut_fixture();
    assert_matches(&tasks, "/möbel/", &[false, true]);
}

// upstream: search.test.py::Test1469::test_explicit_search_insensitive_noregex
#[test]
fn tw_test_search_1469_explicit_search_insensitive_noregex() {
    let tasks = umlaut_fixture();
    assert_matches(&tasks, "/möbel/", &[false, true]);
}

// upstream: search.test.py::TestBug1479::test_description_with_spaces
#[test]
fn tw_test_search_bug1479_description_with_spaces() {
    let tasks = vec![
        spec("one").project("P1").build(),
        spec("one two").project("P2").build(),
    ];
    assert_matches(&tasks, "description:'one two'", &[false, true]);
}

// upstream: search.test.py::TestBug1479::test_description_with_spaces_alternative_syntax
#[test]
#[ignore = "FAIL: the tokenizer does not unescape a backslash-escaped space; `description:one\\ two` becomes `description:one\\` plus a separate `two` term, so nothing matches"]
fn tw_test_search_bug1479_description_with_spaces_alternative() {
    let tasks = vec![
        spec("one").project("P1").build(),
        spec("one two").project("P2").build(),
    ];
    assert_matches(&tasks, "description:one\\ two", &[false, true]);
}

// ==================================================================
// uuid.test.py (filter-owned methods)
// ==================================================================

// upstream: uuid.test.py::TestFeature891::test_uuid_filter
#[test]
fn tw_test_uuid_feature891_uuid_filter() {
    let mut ctx = TestContext::new();
    let one = ctx.add("one", None, None, None, None);
    let two = ctx.add("two", None, None, None, None);
    let one_task = stored_task(&mut ctx, &one);
    let two_task = stored_task(&mut ctx, &two);

    for length in (8..=35).rev() {
        let prefix = &one[..length];
        assert!(
            matches_query(&one_task, prefix),
            "uuid prefix of length {length} should match its own task"
        );
        assert!(
            !matches_query(&two_task, prefix),
            "uuid prefix of length {length} should not match another task"
        );
    }
}

// ==================================================================
// tw-262.test.py
// ==================================================================

fn tw262_fixture() -> (taskchampion::Task, taskchampion::Task) {
    (
        spec("Taskwarrior project").project("tw").build(),
        spec("Another project").project("something_else").build(),
    )
}

fn assert_tw262_exclusion(query: &str) {
    let (tw, other) = tw262_fixture();
    assert!(
        matches_query(&other, query),
        "query {query:?} should include the something_else project task"
    );
    assert!(
        !matches_query(&tw, query),
        "query {query:?} should exclude the tw project task"
    );
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt
#[test]
fn tw_test_tw262_proj_isnt() {
    assert_tw262_exclusion("project.isnt:tw");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_spaces
#[test]
fn tw_test_tw262_proj_isnt_spaces() {
    assert_tw262_exclusion(" project.isnt:tw ");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_space_leading
#[test]
fn tw_test_tw262_proj_isnt_space_leading() {
    assert_tw262_exclusion(" project.isnt:tw");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_space_trailing
#[test]
fn tw_test_tw262_proj_isnt_space_trailing() {
    assert_tw262_exclusion("project.isnt:tw ");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_parenthesis
#[test]
fn tw_test_tw262_proj_isnt_parenthesis() {
    assert_tw262_exclusion("(project.isnt:tw)");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_parenthesis_space_leading
#[test]
fn tw_test_tw262_proj_isnt_parenthesis_space_leading() {
    assert_tw262_exclusion(" (project.isnt:tw)");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_parenthesis_space_leading_double
#[test]
fn tw_test_tw262_proj_isnt_parenthesis_space_leading_double() {
    assert_tw262_exclusion(" ( project.isnt:tw)");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_parenthesis_space_trailing
#[test]
fn tw_test_tw262_proj_isnt_parenthesis_space_trailing() {
    assert_tw262_exclusion("(project.isnt:tw) ");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_parenthesis_space_trailing_double
#[test]
fn tw_test_tw262_proj_isnt_parenthesis_space_trailing_double() {
    assert_tw262_exclusion("(project.isnt:tw ) ");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_spaces_parenthesis
#[test]
fn tw_test_tw262_proj_isnt_spaces_parenthesis() {
    assert_tw262_exclusion(" (project.isnt:tw) ");
}

// upstream: tw-262.test.py::TestBug262::test_proj_isnt_spaces_parenthesis_double
#[test]
fn tw_test_tw262_proj_isnt_spaces_parenthesis_double() {
    assert_tw262_exclusion(" ( project.isnt:tw ) ");
}

// ------------------------------------------------------------------
// Helpers shared with other compat modules.
// ------------------------------------------------------------------

/// Fetch the underlying taskchampion task for `uuid` from the context replica.
fn stored_task(ctx: &mut TestContext, uuid: &str) -> taskchampion::Task {
    let replica = ctx.state.replica.as_mut().expect("replica");
    let task_uuid = uuid.parse::<taskchampion::Uuid>().expect("parse uuid");
    block_on(replica.get_task(task_uuid))
        .expect("get task")
        .expect("task exists")
}

fn today_midnight(now: DateTime<Utc>) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(now.year(), now.month(), now.day(), 0, 0, 0)
        .single()
        .unwrap_or(now)
}
