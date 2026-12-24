import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/models/task_context.dart';
import 'package:taskdroid/services/calendar_service.dart';
import 'package:taskdroid/services/home_widget_service.dart';
import 'package:taskdroid/services/profile_storage.dart';
import 'package:taskdroid/services/task_context_service.dart';
import 'package:taskdroid/services/task_filter_service.dart';
import 'package:taskdroid/models/task_queue_view.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/services/task_tab_service.dart';
import 'package:taskdroid/services/task_query_language.dart';
import 'package:taskdroid/src/rust/api.dart';

class TaskState extends ChangeNotifier {
  TaskState({TaskRepository? repository})
    : _repo = repository ?? TaskRepository();

  final TaskRepository _repo;
  final TaskFilterService _filterService = TaskFilterService();
  final TaskTabService _tabService = TaskTabService();
  final TaskContextService _ctxService = TaskContextService();
  final CalendarService _calendarService = CalendarService();

  bool _isSyncing = false;
  String? _currentProfileId;
  bool _isCalendarSyncEnabled = false;
  int? _calendarId;
  int? _calendarReminderMinutes;
  Timer? _debounceFilterTimer;
  TaskQueueView _queueView = TaskQueueView.ready;
  final Set<String> _selectedUuids = {};
  final HomeWidgetService _homeWidgets = HomeWidgetService();
  Future<void>? _profileLoad;

  TaskManager? get taskManager => _repo.taskManager;
  List<TaskView> get pendingTasks => _repo.readyTasks;
  List<TaskView> get waitingTasks => _repo.waitingTasks;
  List<TaskView> get scheduledTasks => _repo.scheduledTasks;
  List<TaskView> get allTasks => _repo.allTasks;
  TaskQueueView get queueView => _queueView;
  bool get isLoading => _repo.isLoading;
  bool get isSyncing => _isSyncing;
  String? get error => _repo.error;
  String get searchQuery => _filterService.searchQuery;
  TaskQuery get parsedSearchQuery =>
      _filterService.parseQuery(effectiveSearchQuery);
  Set<String> get includeTags => _filterService.includeTags;
  Set<String> get excludeTags => _filterService.excludeTags;
  FilterMatchMode get tagMatchMode => _filterService.tagMatchMode;
  Set<String> get includeProjects => _filterService.includeProjects;
  Set<String> get excludeProjects => _filterService.excludeProjects;
  FilterMatchMode get projectMatchMode => _filterService.projectMatchMode;
  List<FilterTab> get filterTabs => _tabService.filterTabs;
  String? get currentProfileId => _currentProfileId;
  Set<String> get selectedTaskUuids => Set.unmodifiable(_selectedUuids);
  bool get isSelectionMode => _selectedUuids.isNotEmpty;

  bool get usesExplicitStatusScope =>
      _filterService.parseQuery(effectiveSearchQuery).usesExplicitStatusScope;

  /// The loaded tasks of the current queue, or of the whole search when it
  /// names a status.
  List<TaskView> get displaySourceTasks => _repo.pageFor(_queueView).tasks;

  /// How many tasks [view] has, loaded or not.
  int queueCount(TaskQueueView view) => _repo.queuePage(view).total;

  bool get hasMoreTasks => _repo.pageFor(_queueView).hasMore;

  /// How many tasks the current list has, loaded or not. The client-side
  /// tag and project filters are stricter than the query, so until
  /// everything is loaded this can be slightly high.
  int get resultCount {
    final page = _repo.pageFor(_queueView);
    return page.total - (page.tasks.length - filteredTasks.length);
  }

  FilterTab? get currentTab => _tabService.currentTab();

  List<TaskContext> get contexts => _ctxService.contexts;
  TaskContext? get activeContext => _ctxService.activeContext;
  bool get hasActiveContext => _ctxService.activeContext != null;

  String get effectiveSearchQuery {
    return combineQueries(
      _ctxService.activeContext?.searchQuery ?? '',
      _buildFilterQuery(),
    );
  }

  Set<String> get allTags => _repo.allTags;
  Set<String> get allProjects => _repo.allProjects;

  /// Opens [profile] and loads its tasks. A second call for a profile that is
  /// still opening waits for the first one.
  Future<void> loadProfile(Profile profile, {bool forceReload = false}) {
    final running = _profileLoad;
    if (!forceReload && running != null && _currentProfileId == profile.id) {
      return running;
    }
    late final Future<void> load;
    load = _loadProfile(profile, forceReload: forceReload).whenComplete(() {
      if (identical(_profileLoad, load)) _profileLoad = null;
    });
    return _profileLoad = load;
  }

  Future<void> _loadProfile(
    Profile profile, {
    required bool forceReload,
  }) async {
    if (!forceReload &&
        _repo.taskManager != null &&
        _currentProfileId == profile.id) {
      if (_repo.readyTasks.isEmpty && !_repo.isLoading) {
        await Future.wait([
          refreshPendingTasks(),
          _repo.refreshAutocompleteData(),
        ]);
      }
      return;
    }

    if (!forceReload && _repo.isLoading && _currentProfileId == profile.id) {
      return;
    }

    if (_currentProfileId != profile.id) _selectedUuids.clear();
    _currentProfileId = profile.id;
    refreshCalendarConfig(profile);
    notifyListeners();

    try {
      final dbDir = await resolveProfileStorageDir(profile);

      await _repo.loadProfile(profile.id, dbDir.path, forceReload: forceReload);
      // Another profile was opened meanwhile; its tabs must not be replaced.
      if (_currentProfileId != profile.id) return;

      await _tabService.loadTabs(profile.id, _filterService);
      await _loadContexts(profile.id);

      await Future.wait([
        refreshPendingTasks(),
        _repo.refreshAutocompleteData(),
      ]);
    } catch (e) {
      debugPrint('Failed to load profile: $e');
      notifyListeners();
    }
  }

  void refreshCalendarConfig(Profile profile) {
    _isCalendarSyncEnabled = profile.calendarSync;
    _calendarId = profile.calendarId;
    _calendarReminderMinutes = profile.calendarReminderMinutes;
  }

  /// Reloads the list after the tasks may have changed, and brings this
  /// profile's home-screen widgets up to date.
  Future<void> refreshPendingTasks() async {
    // Taken together and before the reload: the profile may change meanwhile.
    final profileId = _repo.currentProfileId;
    final manager = _repo.taskManager;
    await _reloadTasks();
    if (profileId == null || manager == null) return;
    unawaited(_homeWidgets.refreshProfile(profileId, manager));
  }

  Future<void> _reloadTasks() async {
    final refresh = _repo.refreshPendingTasks(
      effectiveSearchQuery,
      keep: Set.of(_selectedUuids),
    );
    // The repository flips isLoading synchronously, so announce the load now;
    // otherwise the progress bar and dim only appear once it has finished.
    if (_repo.isLoading) notifyListeners();
    await refresh;
    _filterService.invalidateCache();
    await _loadUntilVisible();
    notifyListeners();
  }

  /// Loads the next tasks of the current list, for when it nears its end.
  Future<void> loadMoreTasks() async {
    if (!await _repo.loadMore(_queueView)) return;
    _filterService.invalidateCache();
    await _loadUntilVisible();
    notifyListeners();
  }

  /// Loads on while the client-side filters hide every loaded task, so the
  /// list does not claim there are no matches when a later page has some.
  Future<void> _loadUntilVisible() async {
    while (hasMoreTasks && filteredTasks.isEmpty) {
      if (!await _repo.loadMore(_queueView)) return;
      _filterService.invalidateCache();
    }
  }

  List<TaskView> get filteredTasks => _filterService.getFilteredTasks(
    source: displaySourceTasks,
    queueView: _queueView,
    effectiveSearchQuery: effectiveSearchQuery,
  );

  /// Brings every profile's home-screen widgets up to date.
  Future<void> refreshHomeWidgets(List<Profile> profiles) =>
      _homeWidgets.refreshAll(
        profiles,
        openManagers: {
          if (_repo.taskManager case final manager?)
            if (_repo.currentProfileId case final id?) id: manager,
        },
      );

  Future<void> refreshAutocompleteData() async {
    await _repo.refreshAutocompleteData();
    notifyListeners();
  }

  String _buildFilterQuery() => _filterService.buildFilterQuery();

  @visibleForTesting
  bool matchesTaskFilters(TaskView task) =>
      _filterService.matchesTaskFilters(task, DateTime.now().toUtc());

  void setQueueView(TaskQueueView view) {
    if (_queueView == view) return;
    _queueView = view;
    _filterService.invalidateCache();
    notifyListeners();
    if (hasMoreTasks && filteredTasks.isEmpty) unawaited(loadMoreTasks());
  }

  TaskView? findTaskByUuid(String uuid) => _repo.findTaskByUuid(uuid);

  Future<TaskView?> getTaskByUuid(String uuid) async =>
      _repo.getTaskByUuid(uuid);

  /// Keeps [uuid] loaded while a screen shows it. See
  /// [TaskRepository.pinTask].
  Future<void> pinTask(String uuid) async {
    await _repo.pinTask(uuid);
    notifyListeners();
  }

  void unpinTask(String uuid) => _repo.unpinTask(uuid);

  /// Every pending task, whatever the current search, filters and context.
  Future<List<TaskView>> loadOpenTasks() => _repo.loadOpenTasks();

  Future<String?> createTask(CreateTaskParams params) async {
    final result = await _repo.createTask(params);
    if (result.error != null) return result.error;

    await refreshPendingTasks();
    await refreshAutocompleteData();

    if (_isCalendarSyncEnabled && result.uuid != null) {
      final newTask = await _repo.getTaskByUuid(result.uuid!);
      if (newTask != null) {
        try {
          await _calendarService.syncTask(
            newTask,
            calendarId: _calendarId,
            reminderMinutes: _calendarReminderMinutes,
          );
        } catch (e) {
          return 'Calendar sync failed.';
        }
      }
    }
    return null;
  }

  /// Runs a single-task repository [mutation], then drops the task from the
  /// calendar. A repository error is returned as is, and stops the calendar
  /// delete and the reload; a calendar error stops the reload.
  Future<String?> _mutateAndUncalendar(
    Future<String?> Function(String uuid) mutation,
    String uuid, {
    bool refresh = false,
  }) async {
    final result = await mutation(uuid);
    if (result != null) return result;
    if (_isCalendarSyncEnabled) {
      try {
        await _calendarService.deleteTask(uuid);
      } catch (e) {
        return 'Calendar sync failed.';
      }
    }
    if (refresh) {
      await refreshPendingTasks();
      await refreshAutocompleteData();
    }
    return null;
  }

  Future<String?> markTaskDone(String uuid) =>
      _mutateAndUncalendar(_repo.markTaskDone, uuid);

  Future<String?> deleteTask(String uuid) =>
      _mutateAndUncalendar(_repo.deleteTask, uuid);

  Future<String?> deleteTaskSingle(String uuid) =>
      _mutateAndUncalendar(_repo.deleteTaskSingle, uuid, refresh: true);

  Future<String?> deleteTaskSeries(String uuid) =>
      _mutateAndUncalendar(_repo.deleteTaskSeries, uuid, refresh: true);

  Future<String?> markTaskDoneSingle(String uuid) =>
      _mutateAndUncalendar(_repo.markTaskDoneSingle, uuid, refresh: true);

  Future<String?> updateTask(String uuid, UpdateTaskParams params) async {
    final result = await _repo.updateTask(uuid, params);
    if (result != null) return result;
    await refreshPendingTasks();
    await refreshAutocompleteData();

    if (_isCalendarSyncEnabled) {
      final updated = await _repo.getTaskByUuid(uuid);
      if (updated != null) {
        try {
          await _calendarService.syncTask(
            updated,
            calendarId: _calendarId,
            reminderMinutes: _calendarReminderMinutes,
          );
        } catch (e) {
          return 'Calendar sync failed.';
        }
      }
    }
    return null;
  }

  Future<String?> updateTaskSeries(String uuid, UpdateTaskParams params) async {
    final task = await getTaskByUuid(uuid);
    if (task == null) return 'Task not found';
    final seriesUuid = task.isRecurringTemplate ? task.uuid : task.parentUuid;
    if (seriesUuid == null) return 'Task is not part of a recurring series';
    return await updateTask(seriesUuid, params);
  }

  int get recurrenceLimit => _repo.recurrenceLimit;

  Future<String?> setRecurrenceLimit(int limit) async {
    final result = await _repo.setRecurrenceLimit(limit);
    if (result != null) return result;
    await refreshPendingTasks();
    return null;
  }

  Future<String?> undo() async {
    final result = await _repo.undo();
    if (result.error != null) return result.error;
    await refreshPendingTasks();
    await refreshAutocompleteData();
    if (_isCalendarSyncEnabled) {
      try {
        await _updateCalendar(result.uuids);
      } catch (e) {
        return 'Calendar sync failed.';
      }
    }
    return null;
  }

  /// Makes the calendar events of the tasks [uuids] match their current state.
  Future<void> _updateCalendar(List<String> uuids) async {
    final tasks = {
      for (final task in await _repo.readTasks(uuids)) task.uuid: task,
    };
    for (final uuid in uuids) {
      final task = tasks[uuid];
      if (task != null && task.status == TaskStatus.pending) {
        await _calendarService.syncTask(
          task,
          calendarId: _calendarId,
          reminderMinutes: _calendarReminderMinutes,
        );
      } else {
        await _calendarService.deleteTask(uuid);
      }
    }
  }

  void toggleTaskSelection(String uuid) {
    if (!_selectedUuids.remove(uuid)) _selectedUuids.add(uuid);
    notifyListeners();
  }

  void clearSelection() {
    _selectedUuids.clear();
    notifyListeners();
  }

  Future<String?> bulkMarkDone() => _bulkAction(_repo.bulkMarkDone);

  Future<String?> bulkDelete() => _bulkAction(_repo.bulkDelete);

  /// Applies [action] to the selected tasks, skipping recurring templates.
  Future<String?> _bulkAction(
    Future<String?> Function(List<String> uuids) action,
  ) async {
    final ids = _selectedUuids
        .where(
          (uuid) => _repo.findTaskByUuid(uuid)?.isRecurringTemplate != true,
        )
        .toList();
    if (ids.isEmpty) return null;

    final result = await action(ids);
    if (result != null) return result;

    if (_isCalendarSyncEnabled) {
      final calendarErrors = <String>[];
      for (final id in ids) {
        try {
          await _calendarService.deleteTask(id);
        } catch (e) {
          calendarErrors.add(id);
        }
      }
      if (calendarErrors.isNotEmpty) {
        return 'Calendar sync failed for ${calendarErrors.length} task(s).';
      }
    }
    clearSelection();
    await refreshPendingTasks();
    await refreshAutocompleteData();
    return null;
  }

  void setSearchQuery(String query) {
    _filterService.setSearchQuery(query);
    _scheduleQueryRefresh();
    _tabService.scheduleSave(_currentProfileId, _filterService);
    notifyListeners();
  }

  void _scheduleQueryRefresh() {
    _debounceFilterTimer?.cancel();
    _debounceFilterTimer = Timer(const Duration(milliseconds: 250), () {
      unawaited(_reloadTasks());
    });
  }

  void _refreshQueryNow() {
    _debounceFilterTimer?.cancel();
    unawaited(_reloadTasks());
  }

  /// Applies [change] to the tag/project filters, then saves the tab,
  /// schedules a reload and notifies.
  void _updateFilters(void Function() change) {
    change();
    _tabService.scheduleSave(_currentProfileId, _filterService);
    _scheduleQueryRefresh();
    notifyListeners();
  }

  void toggleTag(String tag) =>
      _updateFilters(() => _filterService.toggleTag(tag));

  void toggleProject(String project) =>
      _updateFilters(() => _filterService.toggleProject(project));

  void toggleExcludedTag(String tag) =>
      _updateFilters(() => _filterService.toggleExcludedTag(tag));

  void toggleExcludedProject(String project) =>
      _updateFilters(() => _filterService.toggleExcludedProject(project));

  void setTagFilters({
    required Set<String> include,
    required Set<String> exclude,
    required FilterMatchMode mode,
  }) => _updateFilters(
    () => _filterService.setTagFilters(
      include: include,
      exclude: exclude,
      mode: mode,
    ),
  );

  void setProjectFilters({
    required Set<String> include,
    required Set<String> exclude,
    required FilterMatchMode mode,
  }) => _updateFilters(
    () => _filterService.setProjectFilters(
      include: include,
      exclude: exclude,
      mode: mode,
    ),
  );

  void clearFilters() {
    _filterService.clearFilters();
    _scheduleQueryRefresh();
    _tabService.scheduleSave(_currentProfileId, _filterService);
    notifyListeners();
  }

  Future<void> switchToTab(String tabId) async {
    await _tabService.switchToTab(tabId, _filterService);
    _filterService.invalidateCache();
    // Update the list with the new tab's filters before any I/O; persisting the
    // tab and reloading the dataset must not hold up the visible switch.
    notifyListeners();
    _refreshQueryNow();
    final profileId = _currentProfileId;
    if (profileId != null) {
      unawaited(_tabService.saveTabs(profileId));
    }
  }

  Future<void> addFilterTab(String name) async {
    await _tabService.addTab(name, _filterService);
    if (_currentProfileId != null) {
      await _tabService.saveTabs(_currentProfileId!);
    }
    notifyListeners();
  }

  Future<void> deleteFilterTab(String id) async {
    await _tabService.deleteTab(id, _filterService);
    if (_currentProfileId != null) {
      await _tabService.saveTabs(_currentProfileId!);
    }
    _filterService.invalidateCache();
    notifyListeners();
  }

  Future<void> renameFilterTab(String id, String name) async {
    await _tabService.renameTab(id, name);
    if (_currentProfileId != null) {
      await _tabService.saveTabs(_currentProfileId!);
    }
    notifyListeners();
  }

  Future<void> _loadContexts(String profileId) async {
    await _ctxService.loadContexts(profileId);
  }

  void defineContext(String name, String query, {String writeQuery = ''}) {
    _ctxService.defineContext(name, query, writeQuery: writeQuery);
    _filterService.invalidateCache();
    notifyListeners();
    if (_currentProfileId != null) {
      unawaited(_ctxService.saveContexts(_currentProfileId!));
    }
  }

  Future<void> deleteContext(String id) async {
    final wasActive = _ctxService.activeContextId == id;
    _ctxService.deleteContext(id);
    _filterService.invalidateCache();
    notifyListeners();
    if (_currentProfileId != null) {
      await _ctxService.saveContexts(_currentProfileId!);
    }
    if (wasActive) {
      unawaited(refreshPendingTasks());
    }
  }

  void setActiveContext(String? id) {
    _ctxService.setActiveContext(id);
    _filterService.invalidateCache();
    notifyListeners();
    if (_currentProfileId != null) {
      unawaited(_ctxService.saveContexts(_currentProfileId!));
    }
    unawaited(refreshPendingTasks());
  }

  Future<void> updateContext(
    String id,
    String name,
    String query, {
    String writeQuery = '',
  }) async {
    _ctxService.updateContext(id, name, query, writeQuery: writeQuery);
    _filterService.invalidateCache();
    notifyListeners();
    if (_currentProfileId != null) {
      await _ctxService.saveContexts(_currentProfileId!);
    }
    if (_ctxService.activeContextId == id) {
      unawaited(refreshPendingTasks());
    }
  }

  String getTaskDescription(String uuid) {
    final task = _repo.findTaskByUuid(uuid);
    if (task != null) {
      return task.description;
    }
    return 'Task (${uuid.substring(0, 8)})';
  }

  Future<int> getTotalTaskCount({bool unfiltered = false}) async {
    return await _repo.getTotalTaskCount(
      unfiltered ? '' : effectiveSearchQuery,
    );
  }

  @override
  void dispose() {
    _tabService.dispose();
    _debounceFilterTimer?.cancel();
    _repo.dispose();
    super.dispose();
  }

  Future<String?> sync(Profile profile) async {
    _isSyncing = true;
    notifyListeners();
    try {
      if (_repo.currentProfileId != profile.id) return "Profile not loaded";
      final manager = _repo.taskManager;
      final error = await _repo.sync(
        url: profile.serverUrl,
        clientId: profile.uuid,
        encryptionSecret: profile.secret,
      );
      if (error != null) return error;

      if (_repo.currentProfileId != profile.id && manager != null) {
        unawaited(_homeWidgets.refreshProfile(profile.id, manager));
      }
      await refreshPendingTasks();
      await refreshAutocompleteData();
      return null;
    } catch (e) {
      return e.toString();
    } finally {
      _isSyncing = false;
      notifyListeners();
    }
  }

  Future<String?> exportData({required bool includeDeleted}) async {
    return await _repo.exportData(includeDeleted: includeDeleted);
  }

  Future<String?> importData(String jsonData) async {
    final result = await _repo.importData(jsonData);
    if (result != null) return result;
    await refreshPendingTasks();
    await refreshAutocompleteData();
    return null;
  }
}
