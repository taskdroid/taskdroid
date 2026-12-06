//! urgency_inherit compatibility tests.
//!
//! Ported from Taskwarrior's `urgency_inherit.test.py`. Upstream reads
//! urgency from `export`; so do these tests. Export ids are not the subject
//! here, so tasks are matched by uuid.

#[allow(unused_imports)]
use super::*;

use taskchampion::chrono::{Local, Months};

/// setUpClass: returns the uuids of tasks 1, 2 and 3.
fn inherit_fixture(ctx: &mut TestContext) -> [String; 3] {
    ctx.state.config.set("urgency.age.coefficient", "0.0");
    ctx.state.config.set("urgency.blocked.coefficient", "0.0");
    ctx.state.config.set("urgency.blocking.coefficient", "0.0");

    // `add one`
    let one = ctx.add("one", None, None, None, None);
    // `add two dep:1`
    let two = ctx.add("two", None, None, None, None);
    ctx.update(
        &two,
        UpdateTaskParams {
            add_depends: vec![one.clone()],
            ..empty_update()
        },
    )
    .expect("dep:1");
    // `add three dep:2 +next due:today-1year`
    let due = (Local::now().date_naive() - Months::new(12))
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_local_timezone(Local)
        .single()
        .expect("unambiguous")
        .to_rfc3339();
    let three = ctx
        .state
        .add_task(CreateTaskParams {
            description: "three".into(),
            tags: vec!["next".into()],
            due: Some(due),
            ..empty_params()
        })
        .expect("add three");
    ctx.update(
        &three,
        UpdateTaskParams {
            add_depends: vec![two.clone()],
            ..empty_update()
        },
    )
    .expect("dep:2");
    [one, two, three]
}

/// `get_tasks`: urgencies of tasks 1, 2 and 3 from `export`.
fn exported_urgencies(ctx: &mut TestContext, uuids: &[String; 3]) -> [f64; 3] {
    let exported: serde_json::Value =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("json");
    let urgency = |uuid: &str| {
        exported
            .as_array()
            .expect("array")
            .iter()
            .find(|t| t["uuid"] == uuid)
            .and_then(|t| t["urgency"].as_f64())
            .expect("exported urgency")
    };
    [urgency(&uuids[0]), urgency(&uuids[1]), urgency(&uuids[2])]
}

// ==================================================================
// urgency_inherit.test.py :: TestUrgencyInherit
// ==================================================================

// upstream: urgency_inherit.test.py::TestUrgencyInherit::test_urgency_inherit_off
#[test]
fn tw_test_urgency_inherit_off() {
    let mut ctx = TestContext::new();
    let uuids = inherit_fixture(&mut ctx);
    ctx.state.config.set("urgency.inherit", "0");
    let [u1, u2, u3] = exported_urgencies(&mut ctx, &uuids);
    assert!(u1 <= u2 && u2 < u3, "{u1} <= {u2} < {u3}");
}

// upstream: urgency_inherit.test.py::TestUrgencyInherit::test_gc_off_mod
#[test]
fn tw_test_urgency_inherit_recursive() {
    let mut ctx = TestContext::new();
    let uuids = inherit_fixture(&mut ctx);
    ctx.state.config.set("urgency.inherit", "0");
    let [u1, u2, u3] = exported_urgencies(&mut ctx, &uuids);
    let oldmax = u1.max(u2).max(u3);

    ctx.state.config.set("urgency.inherit", "1");
    let [u1, u2, u3] = exported_urgencies(&mut ctx, &uuids);
    assert!(oldmax <= u3, "{oldmax} <= {u3}");
    assert!(u1 >= u2 && u2 >= u3, "{u1} >= {u2} >= {u3}");
}
