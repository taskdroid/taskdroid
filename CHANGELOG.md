# Changelog

## [Unreleased]

## [0.4.0] - 2026-12-24

### Added

- Home screen widgets: a task list for a chosen profile, context and filter
  tab, and a quick add button that opens the New Task sheet with the context's
  defaults. Each widget keeps its own setup, whatever is active in the app.

### Changed

- Refreshed the whole app on one set of design tokens. Task rows show the due
  date inline, an urgency pill and distinct priority colours. Active tasks are
  tinted and show how long they have been running. Row details wrap to a
  second line instead of being cut off.
- The Ready / Waiting / Scheduled selector is a segmented pill with counts
  that are never truncated. The search field is a capsule beside it.
- Filter tabs are plain text tabs. Adding and renaming a tab use a sheet.
- Task details, Settings, Profiles & Sync, Data Management, onboarding and the
  drawer are rebuilt on list rows and section cards.
- List rows fade in briefly when the list loads (off with reduce motion).
- Large task lists load faster: the most urgent tasks appear first and more
  load as you scroll. Switching between Ready, Waiting and Scheduled no longer
  reloads the list.
- Upgraded to TaskChampion 3.2 and updated the other Rust dependencies,
  including the TLS libraries.
- The app is smaller, by about a quarter on arm64, as sync backends it never
  used are no longer built in.

### Fixed

- Lists of more than 5,000 tasks are no longer cut off.
- A search with "or" stays inside the active context and filter tab, and the
  result count respects the tag and project filters.
- Calendar sync works with large task lists. With about 800 dated tasks or
  more, no events were added and no error was shown.
- Turning on calendar sync or changing the calendar covers every open task,
  not only those matching the current search and filters.
- Undoing a completed or deleted task restores its calendar event.
- Tasks that block or are blocked by others have the right urgency straight
  after a sync, not only after the next edit or restart.
- The dependency picker offers every open task, not only those matching the
  current search and filters.
- Turning "Trust user CA certificates" on or off applies from the next sync
  or server test, with no app restart.
- A failed sync explains the cause in plain words, such as a refused
  connection or an untrusted certificate, with the full error under Details.
- Profile names that would share a storage folder are rejected in onboarding
  and in the profile editor.
- Until a theme is picked, the app follows the system's light or dark mode, so
  onboarding no longer shows Dark selected on a light screen.
- The Undo message and sync errors go away by themselves instead of staying on
  screen until dismissed.
- Status bar icons are dark in light mode, instead of white on white.
- Search text stays vertically centred in the search field.
- A field focused as the keyboard opens in a sheet is scrolled back into view.

### Removed

- The "Show task state tags" setting. Task rows always show only your own tags;
  searches such as +READY or +ACTIVE still work.

## [0.3.0] - 2026-11-16

### Added

- Taskwarrior-compatible JSON import and export, including import from a local
  JSON file and export to a file. Imports support Taskwarrior 3 JSON as well as
  Taskdroid backups, and update matching tasks by UUID.
- Per-profile calendar selection and reminder settings for calendar sync.
- Calendar sync for tasks with due, scheduled, or wait dates, plus sync status
  in task details.
- Opt-in trust for user-installed Android CA certificates.
- "Test Server" now uses Rust's TLS client and the same trust store as sync.
- Search syntax reference opened from the search field's icon, with tappable
  examples that fill the field (closes #22).
- Appearance setting to hide the Tags and Projects filter chips under the
  search field; active filters stay visible and removable.
- Setting to show Taskwarrior state tags (READY, WAITING, SCHEDULED, ACTIVE)
  in the task list. They are hidden by default; task details keep showing all
  tags (closes #20).

### Changed

- Task editor rebuilt as a single-scroll form sheet: description first,
  project / priority / tags chips, a timeline card for due, scheduled and
  wait, and an Advanced section (duration, repeat rule, until, dependencies,
  UDAs) that starts collapsed for new tasks. Projects and tags are picked in
  their own sheets, with tag suggestions listed inline instead of in a
  floating dropdown.
- Tag and project filter pickers and the context define / edit forms moved
  from dialogs to bottom sheets with a Cancel / Apply bar.
- Every bottom sheet now shares one shape, drag handle and surface, lifts
  above the keyboard, and tapping empty space anywhere dismisses the
  keyboard.
- Spacing, corner radius and motion follow a single set of design tokens;
  animations are disabled when the system reduce-motion setting is on.

- Importing a task with an existing UUID now replaces omitted Taskwarrior fields
  instead of keeping stale values.
- Rust bridge packaging is limited to Android targets; generated bindings and
  dependency metadata were refreshed.

### Fixed

- Calendar sync handles missing event end times and checks both calendar read
  and write permissions, avoiding accidental removal of otherwise valid events.
- HTTPS sync uses Android's certificate store and respects system CAs disabled
  in Settings (closes #19).
- The task list shows a progress bar while it reloads and only dims when a
  load takes a while; queued reloads are coalesced so the latest search query
  wins, and switching filter tabs updates the list immediately (closes #21).
- Taskwarrior virtual tags such as PENDING and UNBLOCKED no longer appear as
  real tags in the task list, task editor or tag suggestions.

## [0.2.1] - 2026-07-27

### Added

- taskrc config system replacing hardcoded urgency coefficients and recurrence limit (#17)
- Config viewer and raw editor on the Credentials page
- Recurrence-limit dialog on the Settings page
- Urgency inheritance from blocked to blocking tasks (`urgency.inherit`)
- Dynamic user coefficients: `urgency.user.tag.*.coefficient`,
  `urgency.user.project.*.coefficient`, `urgency.user.keyword.*.coefficient`
- Arbitrary UDA coefficients via `urgency.uda.<name>.coefficient`
- `pairs_with_prefix()` helper for dynamic taskrc lookups
- Filter tab persistence — last tab restored on app restart

### Changed

- Urgency scoring overhauled to match Taskwarrior behavior:
  generic UDA mechanism replacing hardcoded H/M/L priority, 21-day due ramp
  (up from 14), configurable age max via `urgency.age.max`
- Release build profile: `opt-level=3`, `codegen-units=1`, `panic=abort`,
  `strip=true`
- Narrowed `tokio` to only `sync` features; removed unused `uuid` dependency
- Debug builds use a `.debug` appId suffix with distinct label and icons

### Fixed

- `_dependents.isEmpty` assertion crash when chaining routes from bottom
  sheets and dialogs — all `TextEditingController` usage extracted into
  proper `StatefulWidget` classes; provider mutations deferred until after
  route `await` with `mounted` check (closes #18)
- Generated version file no longer tracked in git

## [0.2.0] - 2026-06-28

### Added

- **Context support with full UI integration** (closes #12)
  - TaskContext model with id, name, searchQuery, writeQuery
  - Context persistence per profile
  - Composite effective search query (context filters AND user filters)
  - Write query defaults pre-fill task editor (tags, project, priority)
  - Context switcher chip in top bar with define/edit/delete dialogs
  - Redesigned AppBar: profile avatar → drawer, context switcher title, sync-only actions
  - Search icon dot shown only for manual search/filters, not context changes
  - clearFilters no longer resets active context

- **Query language engine and structural filters**
  - Recursive-descent parser with AND, OR, NOT grouping and parentheses
  - Terms: tag, project, status, priority, UDA, flag, date
  - Comparison operators (`after:`, `before:`, `is:`, `isnt:`, `has:`, `hasnt:`)
  - Explicit non-pending status triggers global task list fallback (completed/deleted tasks visible)
  - Include/exclude tag and project sets with AND/OR match modes
  - Query autocomplete with inline suggestions for field names, values, operators
  - DUE operator respects forward-looking window (7 days)
  - Warnings on invalid date values; extracted date helper functions

- **Recurrence overhaul**
  - Recurrence limit moved from per-task UDA to worker-level config (0–5)
  - Guardrails: reject clearing recur on recurring tasks; block bulk completion of recurring templates and series
  - Series-vs-instance edit scoping in editor view and Rust-side validation
  - Parse named recurrence rules, shorthands (3w, 2mo), ISO periods (P6M, PT1H)
  - Reap exhausted recurring templates when until has passed with no pending/waiting children
  - Fix child-task wait-offset propagation
  - Migrate scheduled field writes from `sched` to `scheduled` for Taskwarrior compatibility

- **Custom storage location**
  - Choose custom storage directory via settings (preset folders + SAF folder picker)
  - Data-migration dialog (copy old data, delete old) when changing path
  - MANAGE_EXTERNAL_STORAGE permission for direct folder access (optional)
  - Profile name sanitization; auto-migrate legacy ID-based profile directories to name-based

### Fixed

- **Sync encryption secret**: stop trimming the encryption secret; preserve exact byte sequence for TaskChampion PBKDF2 input, preventing "error while unsealing encrypted value". Full Rust error source chain now exposed on sync failures.
- **Calendar errors surfaced**: remove PlatformException suppression in CalendarService; wrap each `_calendarService` call with try/catch so errors are shown to the user instead of silently swallowed.
- **Duplicate query parser**: eliminate the full Dart-side query parser (~950 lines) in favor of a lightweight heuristic scanner; delete task_filter_evaluator.dart (third redundant filter mechanism).
- **Sync isolate re-creation**: replace `compute()`-per-sync with a persistent background isolate, avoiding `RustLib.init()` and `TaskManager()` re-creation on every sync.
- **Query correctness**: fix date comparisons, `_tokenizeQuery` handling of escaped quotes, DUE forward-looking window alignment.
- **Duplicate loadProfile**: remove double-defined `loadProfile` function.
- **clearFilters** no longer resets the active context.

### Changed

- **TaskState god object decomposed** into seven focused services:
  - `TaskRepository` — CRUD, task lists, loadProfile, autocomplete, export/import
  - `TaskFilterService` — filter state, query building, cache, client-side matching
  - `TaskTabService` — filter tab CRUD, SharedPreferences persistence, legacy migration helpers
  - `TaskContextService` — context CRUD, SharedPreferences persistence
  - `TaskSelectionService` — selected task UUIDs, toggle/clear
  - `TaskQueueService` — queue view state (ready/waiting/scheduled), source task resolution
  - `SyncIsolateService` — persistent background isolate with SendPort/ReceivePort message loop
- TaskState reduced from ~1349 to ~600 lines; acts as coordinator delegating to services and calling `notifyListeners()` after mutation.

### Removed

- 9 no-op `#[frb]` attributes from API DTOs and impl blocks (closes #14)
- Full Dart query parser and evaluator (`task_filter_evaluator.dart`)
- `compute()`-per-sync pattern (replaced by persistent isolate)

### Testing

- Introduce Taskwarrior compatibility test suite in Rust (`compat` module) mapped from TW's Python test suite
- `TestContext` wrapper for CLI-like ergonomics; known gaps print info instead of failing
- Update CI workflow actions

[Unreleased]: https://github.com/taskdroid/taskdroid/compare/v0.2.1...master
[0.2.1]: https://github.com/taskdroid/taskdroid/releases/tag/v0.2.1
[0.2.0]: https://github.com/taskdroid/taskdroid/releases/tag/v0.2.0
[0.1.0]: https://github.com/taskdroid/taskdroid/releases/tag/v0.1.0
