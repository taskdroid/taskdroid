//! annotate compatibility tests.

#[allow(unused_imports)]
use super::*;

// n/a: annotate.test.py::TestAnnotate::test_annotate_dateformat,
//      annotate.test.py::TestAnnotationWrapping::*,
//      annotate.test.py::TestBug495::test_double_hyphen_annotation
//   Report rendering of annotations and the CLI's `--` handling.
// n/a: annotate.test.py::TestAnnotation::{test_filterless_annotate_decline,
//      test_filterless_annotate}
//   The confirmation prompt for `annotate` without a filter.

// ==================================================================
// TestAnnotate (TW: annotate.test.py :: TestAnnotate)
//
// Basic annotation lifecycle through the taskwarrior-rs API. Upstream
// `test_annotate` adds foo1/foo2/foo3 to task 1 and renders them in
// insertion order; the library-level core is that every annotation is
// kept, in insertion order, with a valid entry timestamp. Taskwarrior
// stores each annotation independently even when several are added in
// quick succession (`Task::addAnnotation` advances the entry second on
// collision); taskchampion keys annotations by second-resolution entry
// time, so annotations added in the same second collapse. This test
// adds annotations without any spacing and asserts the upstream order
// and count, so it records that library gap.
// ==================================================================
// upstream: annotate.test.py::TestAnnotate::test_annotate
#[test]
#[ignore = "FAIL: taskchampion keys annotations by second-resolution entry time; multiple annotations added in the same second collapse into one (upstream Task::addAnnotation advances the entry second on collision)"]
fn tw_test_annotate_basic() {
    let mut ctx = TestContext::new();

    let uuid = ctx.add("one", None, None, None, None);

    for note in ["foo1", "foo2", "foo3"] {
        ctx.update(
            &uuid,
            UpdateTaskParams {
                add_annotation: Some(note.to_string()),
                ..empty_update()
            },
        )
        .expect("annotate must not error");
    }

    let task = ctx.get(&uuid);
    assert_eq!(task.core.annotations.len(), 3, "three annotations stored");

    // Upstream order is insertion order; no sorting.
    let descriptions: Vec<&str> = task
        .core
        .annotations
        .iter()
        .map(|a| a.description.as_str())
        .collect();
    assert_eq!(
        descriptions,
        vec!["foo1", "foo2", "foo3"],
        "all annotation texts preserved in insertion order"
    );

    for ann in &task.core.annotations {
        assert!(
            parse_iso8601(&ann.entry).is_ok(),
            "annotation entry must be a valid timestamp"
        );
    }
}

// ==================================================================
// TestBug694 (TW: annotate.test.py :: TestBug694)
//
// Annotating a task while also setting a due date in the same operation
// keeps both the annotation and the due date.
// ==================================================================
// upstream: annotate.test.py::TestBug694::test_annotation_with_due
#[test]
fn tw_test_bug_694_annotation_with_due() {
    let mut ctx = TestContext::new();

    let uuid = ctx.add("one", None, None, None, None);

    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_annotation: Some("two".to_string()),
            due: Some(ctx.due_rfc(0)),
            ..empty_update()
        },
    )
    .expect("annotate + due must not error");

    let task = ctx.get(&uuid);
    assert_eq!(task.core.annotations.len(), 1);
    assert_eq!(task.core.annotations[0].description, "two");
    assert!(task.core.due.is_some(), "due date set alongside annotation");
}

// ==================================================================
// TestBug20 (TW: tw-20.test.py)
//
// Editing a task must not delete then re-add untouched annotations:
// their entry timestamps are preserved. Upstream `tw-20` adds
// `1st annotation` then `2nd annotation` in quick succession and
// re-checks both entries after `task edit`. taskchampion keys
// annotations by second-resolution entry time, so two annotations added
// in the same second collapse into one and cannot both be checked.
// ==================================================================
// upstream: tw-20.test.py::TestBug20::test_annotate_edit_does_not_delete
#[test]
#[ignore = "FAIL: taskchampion keys annotations by second-resolution entry time; two annotations added in the same second collapse into one, so TW-20 (both annotation entries preserved across edit) cannot be verified"]
fn tw_test_tw20_edit_preserves_annotations() {
    let mut ctx = TestContext::new();

    let uuid = ctx.add("tw-20", None, None, None, None);
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_annotation: Some("1st annotation".to_string()),
            ..empty_update()
        },
    )
    .expect("annotate");
    ctx.update(
        &uuid,
        UpdateTaskParams {
            add_annotation: Some("2nd annotation".to_string()),
            ..empty_update()
        },
    )
    .expect("annotate");

    let before: Vec<String> = ctx
        .get(&uuid)
        .core
        .annotations
        .iter()
        .map(|a| a.entry.clone())
        .collect();
    assert_eq!(before.len(), 2, "two annotations present before edit");

    // Approximate `task edit` by changing the description (and other
    // fields) without touching annotations.
    ctx.update(
        &uuid,
        UpdateTaskParams {
            description: Some("tw-20 edited".to_string()),
            ..empty_update()
        },
    )
    .expect("edit must not error");

    let after_task = ctx.get(&uuid);

    // Entry timestamps are preserved, insertion order intact, nothing
    // lost or duplicated, and untouched annotations are not re-added.
    let after: Vec<String> = after_task
        .core
        .annotations
        .iter()
        .map(|a| a.entry.clone())
        .collect();
    assert_eq!(before, after, "annotation entries preserved across edit");
    assert_eq!(
        after_task.core.annotations.len(),
        2,
        "no annotation lost or duplicated"
    );
    let descs: Vec<&str> = after_task
        .core
        .annotations
        .iter()
        .map(|a| a.description.as_str())
        .collect();
    assert_eq!(
        descs,
        vec!["1st annotation", "2nd annotation"],
        "annotations untouched, insertion order"
    );
}

// ==================================================================
// denotate.test.py :: TestDenotate
// ==================================================================

/// `<task> annotate <text>` for each text.
fn annotate_all(ctx: &mut TestContext, uuid: &str, notes: &[&str]) {
    for note in notes {
        ctx.update(
            uuid,
            UpdateTaskParams {
                add_annotation: Some(note.to_string()),
                ..empty_update()
            },
        )
        .expect("annotate");
    }
}

/// `<task> denotate [text]`: the library's annotation removal, given the
/// same selector text.
fn denotate(ctx: &mut TestContext, uuid: &str, text: &str) -> Result<()> {
    ctx.update(
        uuid,
        UpdateTaskParams {
            remove_annotations: vec![text.to_string()],
            ..empty_update()
        },
    )
}

fn annotation_texts(ctx: &mut TestContext, uuid: &str) -> Vec<String> {
    ctx.get(uuid)
        .core
        .annotations
        .into_iter()
        .map(|a| a.description)
        .collect()
}

// upstream: denotate.test.py::TestDenotate::test_denotation
#[test]
#[ignore = "FAIL: annotations added in the same second collapse into one, and remove_annotations matches entry timestamps, not annotation text, so `1 denotate alpha` removes nothing"]
fn tw_test_denotation() {
    let mut ctx = TestContext::new();
    let one = ctx.add("one", None, None, None, None);
    annotate_all(&mut ctx, &one, &["alpha", "beta", "beta", "gamma"]);
    let two = ctx.add("two", None, None, None, None);
    annotate_all(&mut ctx, &two, &["alpha", "beta"]);

    // Exact match, one annotation: `1 denotate alpha`, then
    // `_get 1.annotations.1.description` is beta.
    denotate(&mut ctx, &one, "alpha").expect("1 denotate alpha");
    let texts = annotation_texts(&mut ctx, &one);
    assert_eq!(texts.first().map(String::as_str), Some("beta"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "alpha"), "{texts:?}");

    // Partial match, one annotation: `1 denotate gam` deletes gamma.
    denotate(&mut ctx, &one, "gam").expect("1 denotate gam");
    let texts = annotation_texts(&mut ctx, &one);
    assert!(!texts.iter().any(|t| t == "gamma"), "{texts:?}");

    // Failed partial match: `rc.search.case.sensitive=yes 2 denotate AL`.
    ctx.state.config.set("search.case.sensitive", "yes");
    let err = denotate(&mut ctx, &two, "AL")
        .expect_err("2 denotate AL must fail")
        .to_string();
    assert!(
        err.contains("Did not find any matching annotation to be deleted for 'AL'."),
        "got: {err}"
    );
    ctx.state.config.set("search.case.sensitive", "no");

    // Exact match, two annotations: `1 denotate beta` twice, one each time.
    denotate(&mut ctx, &one, "beta").expect("1 denotate beta");
    let texts = annotation_texts(&mut ctx, &one);
    assert_eq!(
        texts.iter().filter(|t| *t == "beta").count(),
        1,
        "{texts:?}"
    );
    denotate(&mut ctx, &one, "beta").expect("1 denotate beta");
    let texts = annotation_texts(&mut ctx, &one);
    assert!(!texts.iter().any(|t| t == "beta"), "{texts:?}");

    // No annotation specified: `2 denotate` deletes alpha, then beta, then
    // fails.
    denotate(&mut ctx, &two, "").expect("2 denotate");
    assert_eq!(annotation_texts(&mut ctx, &two), vec!["beta"]);
    denotate(&mut ctx, &two, "").expect("2 denotate");
    assert!(annotation_texts(&mut ctx, &two).is_empty());
    let err = denotate(&mut ctx, &two, "")
        .expect_err("2 denotate with no annotations must fail")
        .to_string();
    assert!(
        err.contains("The specified task has no annotations that can be deleted."),
        "got: {err}"
    );

    // No matching task: `999 denotate`.
    let err = denotate(&mut ctx, "00000000-0000-0000-0000-000000000999", "")
        .expect_err("999 denotate must fail")
        .to_string();
    assert!(err.contains("No tasks specified."), "got: {err}");
}

// ==================================================================
// TestAnnotation (TW: annotate.test.py :: TestAnnotation)
//
// Blank annotations are rejected by Taskwarrior: `1 annotate` with no
// additional text fails with "Additional text must be provided", and a
// blank annotation string must not be stored. The crate's update_task
// accepts empty annotation strings, so this is a gap. (A library-level
// blank `add_annotation` is `Some("")`; upstream also has no text at
// all, which at the library API is `add_annotation: None` and adds
// nothing, but the strict upstream rejection cannot be reproduced.)
// ==================================================================
// upstream: annotate.test.py::TestAnnotation::test_blank_annotation
#[test]
#[ignore = "FAIL: update_task accepts empty annotation strings; TW rejects blank annotations with 'Additional text must be provided'"]
fn tw_test_blank_annotation_rejected() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("foo", None, None, None, None);

    let result = ctx.update(
        &uuid,
        UpdateTaskParams {
            add_annotation: Some(String::new()),
            ..empty_update()
        },
    );
    assert!(result.is_err(), "blank annotation must be rejected");
}

// ==================================================================
// TestAnnotationPropagation (TW: annotate.test.py :: TestAnnotationPropagation)
//
// Annotating a recurring instance propagates the annotation to the
// template and siblings. The crate has no such propagation. Upstream
// `test_annotate_recurring` adds `foo due:eom recur:weekly`, annotates
// task 2 with `bar`, and checks tasks 1 (template) and 2 (the annotated
// instance) both carry `bar`.
// ==================================================================
// upstream: annotate.test.py::TestAnnotationPropagation::test_annotate_recurring
#[test]
#[ignore = "FAIL: annotation added to a recurring instance is not propagated to template/siblings"]
fn tw_test_annotate_recurring_propagation() {
    let mut ctx = TestContext::new();
    let due = ctx.future_due();
    let _template_uuid = ctx.add("foo", Some(&due), Some("weekly"), None, None);
    ctx.maintain();

    let all = ctx.all_tasks();
    let template = all
        .iter()
        .find(|t| t.core.status == TaskStatus::Recurring)
        .expect("recurring template exists");
    let template_uuid = template.core.uuid.clone();
    let child = all
        .iter()
        .find(|t| {
            t.core.parent_uuid.as_deref() == Some(&template_uuid)
                && t.core.status == TaskStatus::Pending
        })
        .expect("recurring child exists");
    let child_uuid = child.core.uuid.clone();

    ctx.update(
        &child_uuid,
        UpdateTaskParams {
            add_annotation: Some("bar".to_string()),
            ..empty_update()
        },
    )
    .expect("annotate child");
    ctx.maintain();

    // The annotated instance itself must carry 'bar'...
    let child_after = ctx.get(&child_uuid);
    assert!(
        child_after
            .core
            .annotations
            .iter()
            .any(|a| a.description == "bar"),
        "annotation present on annotated instance"
    );

    // ...and propagation must reach the template (and siblings).
    let template_after = ctx.get(&template_uuid);
    assert!(
        template_after
            .core
            .annotations
            .iter()
            .any(|a| a.description == "bar"),
        "annotation should propagate to template"
    );
}

// ==================================================================
// test_annotate_nothing (TW: annotate.test.py :: TestAnnotationPropagation)
//
// Annotating a task that does not exist is rejected with "No tasks
// specified." At the API level, updating a missing task errors.
// ==================================================================
// upstream: annotate.test.py::TestAnnotationPropagation::test_annotate_nothing
#[test]
fn tw_test_annotate_no_tasks() {
    let mut ctx = TestContext::new();

    let missing = "00000000-0000-0000-0000-000000000000".to_string();
    let result = ctx.update(
        &missing,
        UpdateTaskParams {
            add_annotation: Some("no way".to_string()),
            ..empty_update()
        },
    );
    assert!(result.is_err(), "annotating a missing task must error");
}
