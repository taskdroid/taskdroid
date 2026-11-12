# taskwarrior-rs

Taskwarrior semantics for [TaskChampion](https://crates.io/crates/taskchampion).

TaskChampion stores and syncs tasks; it does not implement Taskwarrior's
behaviour. This crate adds that layer: taskrc configuration, urgency scoring,
recurrence, virtual tags, the Taskwarrior filter language, TW3 JSON
import/export, and undo helpers.

```rust
use taskchampion::{Replica, StorageConfig};
use taskwarrior_rs::{CreateTaskParams, Query, TaskDb, TaskFilter, TaskStatus};

let mut db = TaskDb::new();
db.replica = Some(Replica::new(StorageConfig::InMemory.into_storage().unwrap()));
db.add_task(CreateTaskParams {
    description: "Buy milk".to_string(),
    status: TaskStatus::Pending,
    project: None,
    priority: None,
    tags: Vec::new(),
    due: None,
    wait: None,
    scheduled: None,
    recurrence: None,
    until: None,
    udas: Vec::new(),
})
.unwrap();

let filter = TaskFilter {
    status: None,
    project: None,
    tags: Vec::new(),
    search_term: None,
};
let page = db.query_tasks(Query::from_filter(filter, 0, 100)).unwrap();
assert_eq!(page.total, 1);
```

Storage backends and sync are delegated to TaskChampion. The crate contains no
Flutter, async-runtime, or Android-specific code.

This crate is part of the [Taskdroid](https://github.com/taskdroid/taskdroid)
repository and is not published to crates.io. See
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) for Taskwarrior attribution.
