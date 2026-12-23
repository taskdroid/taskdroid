import 'package:flutter/foundation.dart';
import 'package:taskdroid/models/task_queue_view.dart';
import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/services/task_query_language.dart';
import 'package:taskdroid/src/rust/api.dart';

/// The most urgent [tasks] of a list that has [total] in all.
class TaskPage {
  const TaskPage(this.tasks, this.total);

  TaskPage.of(TaskListResult result)
    : this(result.tasks, result.totalCount.toInt());

  static const empty = TaskPage([], 0);

  final List<TaskView> tasks;
  final int total;

  bool get hasMore => tasks.length < total;
}

class TaskRepository {
  /// How many tasks a list loads at a time.
  static const pageSize = 100;

  /// Test seam: the callbacks stand in for a real Rust [TaskManager], so a
  /// test can answer when it wants to.
  TaskRepository({
    Future<QueuePages> Function(String? searchTerm, QueueLimits limits)?
    listQueues,
    Future<TaskListResult> Function(TaskFilter filter)? listTasks,
    Future<List<TaskView>> Function(List<String> uuids)? getTasks,
  }) : _listQueuesOverride = listQueues,
       _listTasksOverride = listTasks,
       _getTasksOverride = getTasks;

  final Future<QueuePages> Function(String? searchTerm, QueueLimits limits)?
  _listQueuesOverride;
  final Future<TaskListResult> Function(TaskFilter filter)? _listTasksOverride;
  final Future<List<TaskView>> Function(List<String> uuids)? _getTasksOverride;

  TaskManager? _taskManager;
  Map<TaskQueueView, TaskPage> _queuePages = const {};

  /// The one list of a search that names a status, which spans all queues.
  /// Null while the queues are loaded instead.
  TaskPage? _statusPage;

  /// The search the loaded pages belong to.
  String? _loadedQuery;
  bool _isLoadingMore = false;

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
  List<TaskView> get readyTasks => queuePage(TaskQueueView.ready).tasks;
  List<TaskView> get waitingTasks => queuePage(TaskQueueView.waiting).tasks;
  List<TaskView> get scheduledTasks => queuePage(TaskQueueView.scheduled).tasks;
  bool get isLoading => _isLoading;
  String? get error => _error;
  String? get currentProfileId => _currentProfileId;
  int get recurrenceLimit => _recurrenceLimit;

  TaskPage queuePage(TaskQueueView view) => _queuePages[view] ?? TaskPage.empty;

  /// What the list shows for [view]. After a search that names a status that
  /// is one list, whatever the view.
  TaskPage pageFor(TaskQueueView view) => _statusPage ?? queuePage(view);

  /// Every task loaded so far.
  List<TaskView> get allTasks =>
      _statusPage?.tasks ??
      [for (final page in _queuePages.values) ...page.tasks];

  /// Finds a listed task, or one that is pinned, selected or fetched since
  /// the last refresh.
  TaskView? findTaskByUuid(String uuid) => _taskByUuid[uuid];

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
    _loadedQuery = null;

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

  /// Loads the first tasks for [effectiveSearchQuery], or as many as were
  /// already loaded for it, so an edit does not shorten a scrolled list.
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
    if (_taskManager == null &&
        _listQueuesOverride == null &&
        _listTasksOverride == null) {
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
      final sameQuery = _loadedQuery == effectiveSearchQuery;
      BigInt limitFor(TaskPage? page) =>
          BigInt.from(_wholePages(sameQuery ? page?.tasks.length ?? 0 : 0));

      TaskPage? statusPage;
      var queuePages = const <TaskQueueView, TaskPage>{};
      if (parseTaskQuery(effectiveSearchQuery).usesExplicitStatusScope) {
        statusPage = TaskPage.of(
          await _listTasks(
            _filter(effectiveSearchQuery, limit: limitFor(_statusPage)),
          ),
        );
      } else {
        final pages = await _listQueues(
          _searchTerm(effectiveSearchQuery),
          QueueLimits(
            ready: limitFor(_queuePages[TaskQueueView.ready]),
            waiting: limitFor(_queuePages[TaskQueueView.waiting]),
            scheduled: limitFor(_queuePages[TaskQueueView.scheduled]),
          ),
        );
        queuePages = {
          TaskQueueView.ready: TaskPage.of(pages.ready),
          TaskQueueView.waiting: TaskPage.of(pages.waiting),
          TaskQueueView.scheduled: TaskPage.of(pages.scheduled),
        };
      }
      final byUuid = {
        for (final page in [?statusPage, ...queuePages.values])
          for (final task in page.tasks) task.uuid: task,
      };
      await _addMissing(byUuid, {..._pinned.keys, ...keep});
      // A newer query arrived while this one was loading, so its result is
      // stale and is dropped; the queued reload below applies the newest one.
      if (_needsRefreshAfterCurrentLoad) return;
      _statusPage = statusPage;
      _queuePages = queuePages;
      _taskByUuid = byUuid;
      _loadedQuery = effectiveSearchQuery;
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

  /// [count] rounded up to whole pages, at least one.
  int _wholePages(int count) =>
      count <= pageSize ? pageSize : (count / pageSize).ceil() * pageSize;

  String? _searchTerm(String query) => query.isEmpty ? null : query;

  TaskFilter _filter(
    String query, {
    TaskStatus? status,
    TaskQueue? queue,
    int offset = 0,
    required BigInt limit,
  }) => TaskFilter(
    status: status,
    tags: const [],
    searchTerm: _searchTerm(query),
    queue: queue,
    offset: BigInt.from(offset),
    limit: limit,
  );

  /// Loads the next tasks of [view]. Returns whether the list grew; false
  /// when there is nothing more, or a load is already running.
  Future<bool> loadMore(TaskQueueView view) async {
    final query = _loadedQuery;
    final page = pageFor(view);
    if (query == null || _isLoading || _isLoadingMore || !page.hasMore) {
      return false;
    }
    _isLoadingMore = true;
    final isStatusPage = _statusPage != null;
    final queue = isStatusPage
        ? null
        : switch (view) {
            TaskQueueView.ready => TaskQueue.ready,
            TaskQueueView.waiting => TaskQueue.waiting,
            TaskQueueView.scheduled => TaskQueue.scheduled,
          };

    try {
      final loaded = page.tasks.length;
      var next = await _listTasks(
        _filter(
          query,
          queue: queue,
          offset: loaded,
          limit: BigInt.from(pageSize),
        ),
      );
      var tasks = [...page.tasks, ...next.tasks];
      // The list changed since the last page (a task stopped waiting, say),
      // so this offset may skip or repeat tasks. Load it again from the top.
      if (next.totalCount.toInt() != page.total) {
        next = await _listTasks(
          _filter(query, queue: queue, limit: BigInt.from(loaded + pageSize)),
        );
        tasks = next.tasks;
      }
      // A refresh started or finished meanwhile; its result wins.
      if (_isLoading || !identical(pageFor(view), page)) return false;

      final grown = TaskPage(tasks, next.totalCount.toInt());
      if (isStatusPage) {
        _statusPage = grown;
      } else {
        _queuePages = {..._queuePages, view: grown};
      }
      for (final task in tasks) {
        _taskByUuid[task.uuid] = task;
      }
      return true;
    } catch (e) {
      debugPrint('loadMore error: $e');
      return false;
    } finally {
      _isLoadingMore = false;
    }
  }

  /// Every pending task, whatever the current search, for the features that
  /// need them all at once.
  ///
  /// Throws when they cannot be read. Calendar sync removes the events of
  /// tasks it is not given, so a failure must not look like an empty list.
  Future<List<TaskView>> loadOpenTasks() async {
    if (_taskManager == null && _listTasksOverride == null) {
      throw StateError('No profile loaded');
    }
    final result = await _listTasks(
      // The largest limit that also fits a 32-bit device.
      _filter('', status: TaskStatus.pending, limit: BigInt.from(0x7fffffff)),
    );
    return result.tasks;
  }

  Future<QueuePages> _listQueues(String? searchTerm, QueueLimits limits) {
    final override = _listQueuesOverride;
    if (override != null) return override(searchTerm, limits);
    return _taskManager!.listQueues(searchTerm: searchTerm, limits: limits);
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

  /// The current state of the tasks [uuids], straight from the database.
  /// Leaves out the ones that do not exist, and throws on a failed read.
  Future<List<TaskView>> readTasks(List<String> uuids) => _getTasks(uuids);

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
      final result = await _taskManager!.listTasks(
        filter: _filter(effectiveSearchQuery, limit: BigInt.one),
      );
      return result.totalCount.toInt();
    } catch (_) {
      return queuePage(TaskQueueView.ready).total +
          queuePage(TaskQueueView.waiting).total;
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

  /// Reverts the last change. [uuids] are the tasks it touched.
  Future<({String? error, List<String> uuids})> undo() async {
    if (_taskManager == null) {
      return (error: 'No profile loaded', uuids: const <String>[]);
    }
    try {
      final uuids = await _taskManager!.undo();
      if (uuids != null) return (error: null, uuids: uuids);
      return (error: 'Nothing to undo', uuids: const <String>[]);
    } catch (e) {
      return (error: 'Undo failed', uuids: const <String>[]);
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
