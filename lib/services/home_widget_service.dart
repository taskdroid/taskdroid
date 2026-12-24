import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:taskdroid/models/home_widget.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/services/profile_storage.dart';
import 'package:taskdroid/services/task_query_language.dart';
import 'package:taskdroid/src/rust/api.dart';

/// The most tasks a list widget keeps, both visible now and coming up.
const _maxTasks = 50;

/// What a list widget draws for [tasks], the results of [query].
///
/// Like the app's Ready list, unless [query] names a status. Waiting and
/// scheduled tasks are included with the time they become ready, so the
/// widget can show them then without the app running.
Map<String, dynamic> buildWidgetSnapshot(
  List<TaskView> tasks,
  String query, {
  required DateTime now,
}) {
  int? millis(String? iso) =>
      iso == null ? null : DateTime.tryParse(iso)?.millisecondsSinceEpoch;

  Map<String, dynamic> row(TaskView task) => {
    'uuid': task.uuid,
    'description': task.description,
    'priority': task.priority,
    'due': ?millis(task.due),
  };

  if (parseTaskQuery(query).usesExplicitStatusScope) {
    return {'tasks': tasks.take(_maxTasks).map(row).toList()};
  }

  final ready = <TaskView>[];
  final upcoming = <(int, TaskView)>[];
  for (final task in tasks) {
    if (task.status != TaskStatus.pending) continue;
    if (!task.isWaitingAt(now) && !task.isScheduledForFuture(now)) {
      ready.add(task);
      continue;
    }
    final wait = millis(task.wait) ?? 0;
    final scheduled = millis(task.scheduled) ?? 0;
    final from = wait > scheduled ? wait : scheduled;
    if (from > now.millisecondsSinceEpoch) upcoming.add((from, task));
  }
  ready.sort((a, b) => b.urgency.compareTo(a.urgency));
  upcoming.sort((a, b) => a.$1.compareTo(b.$1));

  return {
    'tasks': [
      for (final task in ready.take(_maxTasks))
        {...row(task), 'urgency': task.urgency},
      for (final (from, task) in upcoming.take(_maxTasks))
        {...row(task), 'urgency': task.urgency, 'visibleFrom': from},
    ],
  };
}

/// Runs [query] and returns the snapshot as the JSON the widget reads.
Future<String> loadWidgetSnapshot(TaskManager manager, String query) async {
  final result = await manager.listTasks(
    filter: TaskFilter(
      status: null,
      project: null,
      tags: [],
      searchTerm: query.isEmpty ? null : query,
      offset: BigInt.zero,
      limit: BigInt.from(5000),
    ),
  );
  return jsonEncode(
    buildWidgetSnapshot(result.tasks, query, now: DateTime.now().toUtc()),
  );
}

/// Opens [profile]'s database, for a profile the app does not have open.
Future<TaskManager> openTaskManager(Profile profile) async {
  final dir = await resolveProfileStorageDir(profile);
  final manager = TaskManager();
  await manager.loadProfile(directoryPath: dir.path);
  return manager;
}

/// A placed widget; [json] is its [config] as stored.
typedef _Widget = ({int id, String json, HomeWidgetConfig config});

/// Keeps Android home-screen widgets up to date. Does nothing elsewhere.
class HomeWidgetService {
  HomeWidgetService({bool? enabled}) : _enabled = enabled ?? Platform.isAndroid;

  static const _channel = MethodChannel('org.taskdroid/home_widget');

  final bool _enabled;
  bool _isRefreshing = false;
  final Map<String, TaskManager> _pendingRefreshes = {};

  /// Calls [handler] when a widget is tapped while the app is running; get
  /// the tap itself with [takeLaunch].
  void onLaunch(Future<void> Function() handler) {
    if (!_enabled) return;
    _channel.setMethodCallHandler((call) async {
      if (call.method == 'launch') await handler();
    });
  }

  /// The widget tap that opened the app, once; `null` when there is none.
  Future<HomeWidgetLaunch?> takeLaunch() async {
    if (!_enabled) return null;
    try {
      final launch = await _channel.invokeMapMethod<String, dynamic>(
        'takeLaunch',
      );
      if (launch == null) return null;
      return HomeWidgetLaunch(
        action: HomeWidgetAction.values.byName(launch['action'] as String),
        config: _decode(launch['config'] as String),
        uuid: launch['uuid'] as String?,
      );
    } catch (e) {
      debugPrint('Widget launch error: $e');
      return null;
    }
  }

  /// Refreshes the widgets showing [profileId], open in [manager]. Calls made
  /// during a refresh collapse into one more run per profile after it.
  Future<void> refreshProfile(String profileId, TaskManager manager) async {
    if (!_enabled) return;
    _pendingRefreshes[profileId] = manager;
    if (_isRefreshing) return;
    _isRefreshing = true;
    try {
      while (_pendingRefreshes.isNotEmpty) {
        final id = _pendingRefreshes.keys.first;
        final openManager = _pendingRefreshes.remove(id)!;
        final widgets = (await _taskLists()).where(
          (w) => w.config.profileId == id,
        );
        for (final widget in widgets) {
          await _refresh(widget, openManager);
        }
      }
    } finally {
      _isRefreshing = false;
    }
  }

  /// Refreshes every widget. [openManagers] holds the profiles already open,
  /// by id; the others are opened here.
  Future<void> refreshAll(
    List<Profile> profiles, {
    required Map<String, TaskManager> openManagers,
  }) async {
    if (!_enabled) return;
    final managers = {...openManagers};
    for (final widget in await _taskLists()) {
      final id = widget.config.profileId;
      final profile = profiles.where((p) => p.id == id).firstOrNull;
      if (profile == null) {
        await _markDeleted(widget);
        continue;
      }
      try {
        final manager = managers[id] ??= await openTaskManager(profile);
        await _refresh(widget, manager);
      } catch (e) {
        debugPrint('Widget profile error: $e');
      }
    }
  }

  /// Takes a deleted profile's tasks off its widgets.
  Future<void> clearProfile(String profileId) async {
    if (!_enabled) return;
    for (final widget in await _taskLists()) {
      if (widget.config.profileId == profileId) await _markDeleted(widget);
    }
  }

  HomeWidgetConfig _decode(String json) =>
      HomeWidgetConfig.fromJson(jsonDecode(json) as Map<String, dynamic>);

  Future<List<_Widget>> _taskLists() async {
    try {
      final widgets = await _channel.invokeListMethod<Map>('listWidgets');
      return [
        for (final widget in widgets ?? const <Map>[])
          (
            id: widget['id'] as int,
            json: widget['config'] as String,
            config: _decode(widget['config'] as String),
          ),
      ].where((widget) => widget.config.isTaskList).toList();
    } catch (e) {
      debugPrint('Widget list error: $e');
      return [];
    }
  }

  Future<void> _refresh(_Widget widget, TaskManager manager) async {
    try {
      await _save(
        widget,
        await loadWidgetSnapshot(manager, widget.config.query),
      );
    } catch (e) {
      // Keep the last snapshot; the next refresh tries again.
      debugPrint('Widget refresh error: $e');
    }
  }

  Future<void> _markDeleted(_Widget widget) =>
      _save(widget, jsonEncode({'tasks': [], 'message': 'Profile deleted'}));

  // Sends the config back so a widget set up again meanwhile is left alone.
  Future<void> _save(_Widget widget, String snapshot) =>
      _channel.invokeMethod<void>('saveSnapshot', {
        'id': widget.id,
        'config': widget.json,
        'snapshot': snapshot,
      });
}
