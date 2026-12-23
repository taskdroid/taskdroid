import 'package:flutter/foundation.dart';
import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/src/rust/api.dart';

class TaskRepository {
  /// Test seam: [listTasks] and [getTasks] stand in for a real Rust
  /// [TaskManager], so a test can answer when it wants to.
  TaskRepository({
    Future<TaskListResult> Function(TaskFilter filter)? listTasks,
    Future<List<TaskView>> Function(List<String> uuids)? getTasks,
  }) : _listTasksOverride = listTasks,
       _getTasksOverride = getTasks;

  final Future<TaskListResult> Function(TaskFilter filter)? _listTasksOverride;
  final Future<List<TaskView>> Function(List<String> uuids)? _getTasksOverride;

  TaskManager? _taskManager;
  List<TaskView> _allTasks = [];
  List<TaskView> _readyTasks = [];
  List<TaskView> _waitingTasks = [];
  List<TaskView> _scheduledTasks = [];
  Set<String> _allTags = {};
  Set<String> _allProjects = {};

  /// The listed tasks, plus the ones kept for [pinTask] and the selection.
  Map<String, TaskView> _taskByUuid = {};

  /// How many open screens show each task.
  final Map<String, int> _pinned = {};

  bool _isLoading = false;
  String? _error;
  bool _needsRefreshAfterCurrentLoad = false;
  String? _queuedSearchQuery;
  Set<String> _queuedKeep = const {};
  Future<void>? _inFlightRefresh;

  String? _currentProfileId;
  int _recurrenceLimit = 1;

  // --- getters
  TaskManager? get taskManager => _taskManager;
  List<TaskView> get readyTasks => _readyTasks;
  List<TaskView> get waitingTasks => _waitingTasks;
  List<TaskView> get scheduledTasks => _scheduledTasks;
  bool get isLoading => _isLoading;
  String? get error => _error;
  String? get currentProfileId => _currentProfileId;
  int get recurrenceLimit => _recurrenceLimit;

  List<TaskView> get allTasks => _allTasks;

  /// Finds a listed task, or one that is pinned, selected or fetched since
  /// the last refresh.
  TaskView? findTaskByUuid(String uuid) => _taskByUuid[uuid];

  List<TaskView> get dependencyCandidates => [
    ..._readyTasks,
    ..._waitingTasks,
    ..._scheduledTasks,
  ];

  /// The tags and projects of every task, whatever the current filter.
  Set<String> get allTags => _allTags;
  Set<String> get allProjects => _allProjects;

  // --- profile init
  Future<void> loadProfile(
    String profileId,
    String dbDir, {
    bool forceReload = false,
  }) async {
    if (!forceReload &&
        _taskManager != null &&
        _currentProfileId == profileId) {
      return;
    }

    _isLoading = true;
    _error = null;
    _currentProfileId = profileId;

    try {
      _taskManager = TaskManager();
      await _taskManager!.loadProfile(directoryPath: dbDir);

      final configVal = await _taskManager!.getConfigValue(
        key: 'recurrence.limit',
      );
      _recurrenceLimit = configVal != null
          ? (int.tryParse(configVal) ?? 1).clamp(0, 128)
          : 1;
    } catch (e) {
      _error = 'Unable to load profile database.';
      debugPrint('loadProfile error: $e');
    } finally {
      _isLoading = false;
    }
  }

  // --- task fetch/refresh

  /// Loads tasks for [effectiveSearchQuery].
  ///
  /// If a load is already running the newest query wins: it is queued and the
  /// running load applies it once it finishes. Every caller's future completes
  /// only after the last queued reload is done, so `TaskState` can notify once
  /// with the final result.
  ///
  /// The tasks in [keep] stay findable even when the list no longer has them.
  Future<void> refreshPendingTasks(
    String effectiveSearchQuery, {
    Set<String> keep = const {},
  }) {
    if (_taskManager == null && _listTasksOverride == null) {
      return Future<void>.value();
    }

    if (_isLoading) {
      _needsRefreshAfterCurrentLoad = true;
      _queuedSearchQuery = effectiveSearchQuery;
      _queuedKeep = keep;
      return _inFlightRefresh ?? Future<void>.value();
    }

    final refresh = _runRefresh(effectiveSearchQuery, keep);
    _inFlightRefresh = refresh;
    return refresh;
  }

  Future<void> _runRefresh(
    String effectiveSearchQuery,
    Set<String> keep,
  ) async {
    _isLoading = true;
    _error = null;

    try {
      final filter = TaskFilter(
        status: null,
        project: null,
        tags: [],
        searchTerm: effectiveSearchQuery.isEmpty ? null : effectiveSearchQuery,
        offset: BigInt.from(0),
        limit: BigInt.from(5000),
      );

      final result = await _listTasks(filter);
      final byUuid = {for (final task in result.tasks) task.uuid: task};
      await _addMissing(byUuid, {..._pinned.keys, ...keep});
      // A newer query arrived while this one was loading, so its result is
      // stale and is dropped; the queued reload below applies the newest one.
      if (_needsRefreshAfterCurrentLoad) return;
      final now = DateTime.now().toUtc();
      final ready = <TaskView>[];
      final waiting = <TaskView>[];
      final scheduled = <TaskView>[];
      _allTasks = result.tasks;
      _taskByUuid = byUuid;

      for (final task in result.tasks) {
        if (task.status == TaskStatus.pending) {
          if (task.isWaitingAt(now)) {
            waiting.add(task);
          } else if (task.isScheduledForFuture(now)) {
            scheduled.add(task);
          } else {
            ready.add(task);
          }
        }
      }

      ready.sort((a, b) => b.urgency.compareTo(a.urgency));
      waiting.sort((a, b) => b.urgency.compareTo(a.urgency));
      scheduled.sort((a, b) => b.urgency.compareTo(a.urgency));

      _readyTasks = ready;
      _waitingTasks = waiting;
      _scheduledTasks = scheduled;
      _error = null;
    } catch (e) {
      _error = 'Failed to sync with local database.';
      debugPrint('refreshPendingTasks error: $e');
    } finally {
      _isLoading = false;
      if (_needsRefreshAfterCurrentLoad) {
        _needsRefreshAfterCurrentLoad = false;
        final query = _queuedSearchQuery ?? effectiveSearchQuery;
        _queuedSearchQuery = null;
        // Await the queued reload so this future, and every caller waiting on
        // it, resolves once the final result has actually been applied.
        await refreshPendingTasks(query, keep: _queuedKeep);
      }
    }
  }

  Future<TaskListResult> _listTasks(TaskFilter filter) {
    final override = _listTasksOverride;
    if (override != null) return override(filter);
    return _taskManager!.listTasks(filter: filter);
  }

  /// Adds the tasks [uuids] and the ones they depend on to [tasks], unless
  /// they are already there.
  Future<void> _addMissing(
    Map<String, TaskView> tasks,
    Set<String> uuids,
  ) async {
    Future<void> add(Iterable<String> wanted) async {
      final missing = {
        for (final uuid in wanted)
          if (!tasks.containsKey(uuid)) uuid,
      };
      if (missing.isEmpty) return;
      for (final task in await _getTasks(missing.toList())) {
        tasks.putIfAbsent(task.uuid, () => task);
      }
    }

    try {
      await add(uuids);
      await add([for (final uuid in uuids) ...?tasks[uuid]?.depends]);
    } catch (e) {
      debugPrint('Failed to load tasks outside the list: $e');
    }
  }

  Future<List<TaskView>> _getTasks(List<String> uuids) async {
    final override = _getTasksOverride;
    if (override != null) return override(uuids);
    return await _taskManager?.getTasks(uuidStrs: uuids) ?? const [];
  }

  /// Keeps [uuid] and the tasks it depends on loaded across refreshes, for a
  /// screen that shows it, until a matching [unpinTask].
  Future<void> pinTask(String uuid) async {
    _pinned.update(uuid, (count) => count + 1, ifAbsent: () => 1);
    // Again if a refresh replaced the tasks meanwhile without this pin.
    Map<String, TaskView> tasks;
    do {
      tasks = _taskByUuid;
      await _addMissing(tasks, {uuid});
    } while (!identical(tasks, _taskByUuid));
  }

  void unpinTask(String uuid) {
    final count = _pinned[uuid] ?? 0;
    if (count > 1) {
      _pinned[uuid] = count - 1;
    } else {
      _pinned.remove(uuid);
    }
  }

  /// Reloads [allTags] and [allProjects].
  Future<void> refreshAutocompleteData() async {
    if (_taskManager == null) return;

    try {
      final labels = await _taskManager!.taskLabels();
      _allTags = userTags(labels.tags).toSet();
      _allProjects = labels.projects.toSet();
    } catch (e) {
      debugPrint('Failed to refresh autocomplete data: $e');
    }
  }

  Future<TaskView?> getTaskByUuid(String uuid) async {
    final cached = _taskByUuid[uuid];
    if (cached != null) return cached;
    if (_taskManager == null) return null;
    try {
      final task = await _taskManager!.getTask(uuidStr: uuid);
      _taskByUuid[task.uuid] = task;
      return task;
    } catch (e) {
      debugPrint('getTaskByUuid: failed to fetch task $uuid: $e');
      return null;
    }
  }

  Future<int> getTotalTaskCount(String effectiveSearchQuery) async {
    if (_taskManager == null) return 0;

    try {
      final filter = TaskFilter(
        status: null,
        project: null,
        tags: [],
        searchTerm: effectiveSearchQuery.isEmpty ? null : effectiveSearchQuery,
        offset: BigInt.from(0),
        limit: BigInt.from(1),
      );
      final result = await _taskManager!.listTasks(filter: filter);
      return result.totalCount.toInt();
    } catch (_) {
      return _readyTasks.length + _waitingTasks.length;
    }
  }

  // --- mutations
  Future<({String? error, String? uuid})> createTask(
    CreateTaskParams params,
  ) async {
    if (_taskManager == null) return (error: 'No profile loaded', uuid: null);
    try {
      final uuid = await _taskManager!.addTask(params: params);
      return (error: null, uuid: uuid);
    } catch (e) {
      return (error: e.toString(), uuid: null);
    }
  }

  /// Runs [action] on the loaded manager. Returns 'No profile loaded' when
  /// none is loaded, the error text when [action] throws, and null otherwise.
  Future<String?> _withManager(
    Future<void> Function(TaskManager manager) action,
  ) async {
    final manager = _taskManager;
    if (manager == null) return 'No profile loaded';
    try {
      await action(manager);
      return null;
    } catch (e) {
      return e.toString();
    }
  }

  Future<String?> markTaskDone(String uuid) =>
      _withManager((m) => m.doneTasks(uuidStrs: [uuid]));

  Future<String?> deleteTask(String uuid) =>
      _withManager((m) => m.deleteTasks(uuidStrs: [uuid]));

  Future<String?> deleteTaskSingle(String uuid) =>
      _withManager((m) => m.deleteTaskSingle(uuidStr: uuid));

  Future<String?> deleteTaskSeries(String uuid) =>
      _withManager((m) => m.deleteTaskSeries(uuidStr: uuid));

  Future<String?> markTaskDoneSingle(String uuid) =>
      _withManager((m) => m.doneTaskSingle(uuidStr: uuid));

  Future<String?> updateTask(String uuid, UpdateTaskParams params) =>
      _withManager((m) => m.updateTask(uuidStr: uuid, params: params));

  Future<String?> undo() async {
    if (_taskManager == null) return 'No profile loaded';
    try {
      final success = await _taskManager!.undo();
      if (success) return null;
      return 'Nothing to undo';
    } catch (e) {
      return 'Undo failed';
    }
  }

  Future<String?> bulkMarkDone(List<String> uuids) async {
    if (_taskManager == null) return null;
    if (uuids.isEmpty) return null;
    try {
      await _taskManager!.doneTasks(uuidStrs: uuids);
      return null;
    } catch (e) {
      return 'Bulk operation failed';
    }
  }

  Future<String?> bulkDelete(List<String> uuids) async {
    if (_taskManager == null) return null;
    if (uuids.isEmpty) return null;
    try {
      await _taskManager!.deleteTasks(uuidStrs: uuids);
      return null;
    } catch (e) {
      return 'Bulk delete failed';
    }
  }

  Future<String?> setRecurrenceLimit(int limit) {
    final normalized = limit < 0 ? 0 : limit;
    return _withManager((m) async {
      await m.setRecurrenceLimit(limit: BigInt.from(normalized));
      _recurrenceLimit = normalized;
    });
  }

  // --- import/export
  Future<String?> exportData({required bool includeDeleted}) async {
    if (_taskManager == null) return null;
    return await _taskManager!.exportTasks(includeDeleted: includeDeleted);
  }

  Future<String?> importData(String jsonData) async {
    if (_taskManager == null) return "Profile not loaded";
    try {
      await _taskManager!.importTasks(jsonData: jsonData);
      return null;
    } catch (e) {
      return e.toString();
    }
  }

  /// Syncs the loaded profile with its sync server. Returns an error message,
  /// or null on success.
  ///
  /// Sync goes through the same [TaskManager] as everything else. TaskChampion
  /// holds a write transaction for the whole sync, so a second replica on the
  /// same database would not make the list usable meanwhile; its queries would
  /// fail with "database is locked" after SQLite's busy timeout. Through one
  /// manager they wait for the sync instead.
  Future<String?> sync({
    required String url,
    required String clientId,
    required String encryptionSecret,
  }) async {
    if (_taskManager == null) return "Profile not loaded";
    try {
      await _taskManager!.sync_(
        url: url,
        clientId: clientId,
        encryptionSecret: encryptionSecret,
      );
      return null;
    } catch (e) {
      return e.toString();
    }
  }

  // --- dispose
  void dispose() {
    _taskByUuid.clear();
  }
}
