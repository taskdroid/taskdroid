import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/models/task_queue_view.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/src/rust/api.dart';

import 'test_task.dart';

TaskView _task({String description = 'task'}) =>
    makeTask(description: description);

/// Task source whose `listQueues` answers only when the test says so.
class _DelayedTaskSource {
  final List<Completer<QueuePages>> _pending = [];

  Future<QueuePages> list(String? searchTerm, QueueLimits limits) {
    final completer = Completer<QueuePages>();
    _pending.add(completer);
    return completer.future;
  }

  void complete(int index, List<TaskView> tasks) {
    _pending[index].complete(
      QueuePages(
        ready: pageOf(tasks),
        waiting: pageOf(const []),
        scheduled: pageOf(const []),
      ),
    );
  }
}

/// Undoes a change to [touched], after which only [remaining] exist.
class _UndoRepository extends TaskRepository {
  _UndoRepository(this.touched, this.remaining);

  final List<String> touched;

  /// Null when the tasks cannot be read.
  final List<TaskView>? remaining;

  @override
  Future<({String? error, List<String> uuids})> undo() async =>
      (error: null, uuids: touched);

  @override
  Future<List<TaskView>> readTasks(List<String> uuids) async =>
      remaining ?? (throw Exception('no'));
}

void main() {
  group('loading state', () {
    test('refreshPendingTasks notifies while the load is running', () async {
      final source = _DelayedTaskSource();
      final state = TaskState(
        repository: TaskRepository(listQueues: source.list),
      );
      final loadingAtNotify = <bool>[];
      state.addListener(() => loadingAtNotify.add(state.isLoading));

      final refresh = state.refreshPendingTasks();

      expect(state.isLoading, isTrue);
      expect(loadingAtNotify, [true]);

      source.complete(0, [_task()]);
      await refresh;

      expect(state.isLoading, isFalse);
      expect(loadingAtNotify, [true, false]);
    });

    test('switching pills repartitions without reloading', () async {
      final source = _DelayedTaskSource();
      final state = TaskState(
        repository: TaskRepository(listQueues: source.list),
      );
      final loading = state.refreshPendingTasks();
      source.complete(0, [_task()]);
      await loading;

      state.setQueueView(TaskQueueView.waiting);

      expect(source._pending, hasLength(1));
      expect(state.isLoading, isFalse);
      expect(state.displaySourceTasks, isEmpty);
      expect(state.allTasks, hasLength(1));
    });

    test('loads on while the filters hide every loaded task', () async {
      final store = FakeTaskStore([
        // The query for +work also finds these; the client-side filter does
        // not.
        for (var i = 0; i < 120; i++) makeTask(uuid: 'h$i', tags: ['homework']),
        makeTask(uuid: 'match', tags: ['work']),
      ]);
      final state = TaskState(repository: store.repository);
      await state.refreshPendingTasks();
      expect(state.resultCount, 121);
      state.toggleTag('work');
      await state.refreshPendingTasks();

      expect(state.filteredTasks.single.uuid, 'match');
      expect(state.resultCount, 1);
      expect(state.hasMoreTasks, isFalse);
      state.dispose();
    });

    test(
      'switching tabs applies the new tab before the reload finishes',
      () async {
        final source = _DelayedTaskSource();
        final state = TaskState(
          repository: TaskRepository(listQueues: source.list),
        );
        await state.addFilterTab('All');
        await state.addFilterTab('Second');
        final firstTabId = state.filterTabs.first.id;
        expect(state.currentTab?.id, isNot(firstTabId));

        var sawLoading = false;
        state.addListener(() {
          if (state.isLoading) sawLoading = true;
        });

        await state.switchToTab(firstTabId);

        // The tab and its filtered list are live while the reload is still out.
        expect(state.currentTab?.id, firstTabId);
        expect(sawLoading, isTrue);
        expect(state.isLoading, isTrue);

        source.complete(0, [_task()]);
        await Future<void>.delayed(Duration.zero);
        await Future<void>.delayed(Duration.zero);

        expect(state.isLoading, isFalse);
      },
    );
  });

  test('the active context applies to every side of an "or" search', () async {
    SharedPreferences.setMockInitialValues({});
    final state = TaskState(repository: FakeTaskStore([]).repository);
    state.defineContext('Work', 'project:work');
    state.setActiveContext(state.contexts.single.id);

    state.setSearchQuery('milk or mom');
    expect(state.effectiveSearchQuery, '(project:work) (milk or mom)');
    state.setSearchQuery('milk');
    expect(state.effectiveSearchQuery, '(project:work) milk');

    await state.refreshPendingTasks();
    state.dispose();
  });

  test('loadOpenTasks ignores the current search', () async {
    SharedPreferences.setMockInitialValues({});
    final filters = <TaskFilter>[];
    final state = TaskState(
      repository: TaskRepository(
        listQueues: (_, _) async => QueuePages(
          ready: pageOf(const []),
          waiting: pageOf(const []),
          scheduled: pageOf(const []),
        ),
        listTasks: (filter) async {
          filters.add(filter);
          return pageOf([_task()]);
        },
      ),
    );
    state.setSearchQuery('milk');
    expect(state.effectiveSearchQuery, isNotEmpty);
    filters.clear();

    final tasks = await state.loadOpenTasks();

    expect(tasks, hasLength(1));
    expect(filters.single.searchTerm, isNull);
    expect(filters.single.status, TaskStatus.pending);
  });

  group('undo with calendar sync on', () {
    TestWidgetsFlutterBinding.ensureInitialized();

    Future<(String?, List<String>)> undo(_UndoRepository repository) async {
      const channel = MethodChannel('org.taskdroid/calendar');
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      final calls = <String>[];
      messenger.setMockMethodCallHandler(channel, (call) async {
        calls.add('${call.method} ${(call.arguments as Map)['uuid']}');
        return true;
      });
      addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
      final state = TaskState(repository: repository)
        ..refreshCalendarConfig(
          Profile(
            id: 'p',
            name: 'P',
            uuid: '',
            secret: '',
            serverUrl: '',
            calendarSync: true,
          ),
        );
      return (await state.undo(), calls);
    }

    test('updates the events of the tasks it touched', () async {
      final due = DateTime.utc(2030).toIso8601String();
      final (error, calls) = await undo(
        _UndoRepository(
          ['back', 'gone', 'done'],
          [
            makeTask(uuid: 'back', due: due),
            makeTask(uuid: 'done', due: due, status: TaskStatus.completed),
          ],
        ),
      );

      expect(error, isNull);
      expect(calls, ['saveTask back', 'deleteTask gone', 'deleteTask done']);
    });

    test('keeps the events when the tasks cannot be read', () async {
      final (error, calls) = await undo(_UndoRepository(['back'], null));

      expect(error, 'Calendar sync failed.');
      expect(calls, isEmpty);
    });
  });

  group('mutations without a profile', () {
    test('single-task actions pass the repository error through', () async {
      final state = TaskState();
      var notified = 0;
      state.addListener(() => notified++);
      expect(await state.markTaskDone('u'), 'No profile loaded');
      expect(await state.deleteTask('u'), 'No profile loaded');
      expect(await state.deleteTaskSingle('u'), 'No profile loaded');
      expect(await state.deleteTaskSeries('u'), 'No profile loaded');
      expect(await state.markTaskDoneSingle('u'), 'No profile loaded');
      expect(notified, 0);
    });

    for (final (name, action) in [
      ('bulkMarkDone', (TaskState s) => s.bulkMarkDone()),
      ('bulkDelete', (TaskState s) => s.bulkDelete()),
    ]) {
      test('$name with nothing selected does nothing', () async {
        final state = TaskState();
        var notified = 0;
        state.addListener(() => notified++);
        expect(await action(state), isNull);
        expect(notified, 0);
      });

      test('$name clears the selection, then refreshes', () async {
        final state = TaskState();
        state.toggleTaskSelection('a');
        state.toggleTaskSelection('b');
        final selectedAtNotify = <int>[];
        state.addListener(
          () => selectedAtNotify.add(state.selectedTaskUuids.length),
        );
        expect(await action(state), isNull);
        expect(state.isSelectionMode, isFalse);
        // clearSelection, refreshPendingTasks, refreshAutocompleteData.
        expect(selectedAtNotify, [0, 0, 0]);
      });
    }
  });
}
