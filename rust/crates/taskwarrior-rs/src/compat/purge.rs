//! Purge-scenario compatibility tests.
//!
//! Ported from Taskwarrior's `purge.test.py`. `TaskDb` has no purge
//! operation, so `TestDelete` (explicit `task <uuid> purge`) has no library
//! call to translate to; it has no test rather than being emulated with
//! taskchampion's `Replica::delete_task`. Only the automatic purge on sync
//! is testable through the library.

#[allow(unused_imports)]
use super::*;

fn exists(ctx: &mut TestContext, uuid: &str) -> bool {
    ctx.state.get_task(uuid.to_string()).is_ok()
}

// ==================================================================
// purge.test.py :: TestAutoPurge
// ==================================================================

// upstream: purge.test.py::TestAutoPurge::test_auto_purge
#[test]
#[ignore = "FAIL: TaskDb::apply_maintenance (db.rs:886) only expires until-tasks and generates recurrence instances; neither it nor sync() (db.rs:610) consults purge.on-sync, so old deleted tasks are never removed"]
fn tw_test_auto_purge() {
    let mut ctx = TestContext::new();
    // Task timestamps are shifted instead of the clock (no faketime).
    let now = Utc::now().timestamp();
    let yesterday = now - 3600 * 24;
    let last_year = now - 265 * 3600 * 24;
    let old_pending = "a1111111-a111-a111-a111-a11111111111";
    let old_completed = "a2222222-a222-a222-a222-a22222222222";
    let new_deleted = "a3333333-a333-a333-a333-a33333333333";
    let old_deleted = "a4444444-a444-a444-a444-a44444444444";
    let payload = format!(
        r#"[
        {{"uuid":"{old_pending}","status":"pending","modified":"{last_year}","description":"x"}},
        {{"uuid":"{old_completed}","status":"completed","modified":"{last_year}","description":"x"}},
        {{"uuid":"{new_deleted}","status":"deleted","modified":"{yesterday}","description":"x"}},
        {{"uuid":"{old_deleted}","status":"deleted","modified":"{last_year}","description":"x"}}
        ]"#
    );
    assert_eq!(ctx.import(&payload).expect("import"), 4);

    // `task sync` (upstream syncs to a local server dir). TaskDb::sync only
    // talks to a remote server, so run the maintenance pass sync performs.
    // By default, purge does not occur.
    ctx.maintain();
    assert!(exists(&mut ctx, old_pending));
    assert!(exists(&mut ctx, old_completed));
    assert!(exists(&mut ctx, new_deleted));
    assert!(exists(&mut ctx, old_deleted));

    // `purge.on-sync=1` then `task sync`: only the old deleted task is purged.
    ctx.state.config.set("purge.on-sync", "1");
    ctx.maintain();
    assert!(exists(&mut ctx, old_pending));
    assert!(exists(&mut ctx, old_completed));
    assert!(exists(&mut ctx, new_deleted));
    assert!(
        !exists(&mut ctx, old_deleted),
        "old deleted task must be purged on sync"
    );
}
