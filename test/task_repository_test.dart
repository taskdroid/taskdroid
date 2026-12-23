import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/src/rust/api.dart';

import 'test_task.dart';

TaskView _task({required String uuid, required String description}) =>
    makeTask(uuid: uuid, description: description);

/// Task source whose `listTasks` answers only when the test says so.
class _DelayedTaskSource {
  final List<TaskFilter> filters = [];
  final List<Completer<TaskListResult>> _pending = [];

  Future<TaskListResult> list(TaskFilter filter) {
    filters.add(filter);
    final completer = Completer<TaskListResult>();
    _pending.add(completer);
    return completer.future;
  }

  void complete(int index, List<TaskView> tasks) {
    _pending[index].complete(
      TaskListResult(tasks: tasks, totalCount: BigInt.from(tasks.length)),
    );
  }
}

Future<void> _settle() => Future<void>.delayed(Duration.zero);

void main() {
  test('a superseded load resolves only after the queued reload', () async {
    final source = _DelayedTaskSource();
    final repository = TaskRepository(listTasks: source.list);

    var firstFinished = false;
    final first = repository
        .refreshPendingTasks('first')
        .whenComplete(() => firstFinished = true);

    await _settle();
    expect(source.filters, hasLength(1));
    expect(source.filters.single.searchTerm, 'first');
    expect(repository.isLoading, isTrue);

    // Second query while the first is still in flight: latest query wins.
    final second = repository.refreshPendingTasks('second');
    await _settle();

    // The stale load finishes; its result is dropped and a reload queued.
    source.complete(0, [_task(uuid: 'stale', description: 'stale')]);
    await _settle();

    expect(
      firstFinished,
      isFalse,
      reason: 'the first call must wait for the queued reload',
    );
    expect(source.filters, hasLength(2));
    expect(source.filters.last.searchTerm, 'second');
    expect(repository.readyTasks, isEmpty);
    expect(repository.isLoading, isTrue);

    source.complete(1, [_task(uuid: 'fresh', description: 'fresh')]);
    await first;
    await second;

    expect(firstFinished, isTrue);
    expect(repository.readyTasks.map((task) => task.uuid), ['fresh']);
    expect(repository.isLoading, isFalse);
    expect(repository.error, isNull);
  });

  test('the final queued reload surfaces its own error', () async {
    final source = _DelayedTaskSource();
    final repository = TaskRepository(listTasks: source.list);

    final first = repository.refreshPendingTasks('first');
    await _settle();
    final second = repository.refreshPendingTasks('second');
    await _settle();

    source.complete(0, [_task(uuid: 'stale', description: 'stale')]);
    await _settle();

    source._pending[1].completeError(StateError('boom'));
    await first;
    await second;

    expect(repository.isLoading, isFalse);
    expect(repository.error, 'Failed to sync with local database.');
  });

  group('tasks outside the list', () {
    final hidden = makeTask(uuid: 'hidden', depends: ['blocker']);
    final blocker = makeTask(uuid: 'blocker');

    (TaskRepository, List<List<String>>) repositoryListing(
      List<TaskView> listed,
    ) {
      final requested = <List<String>>[];
      final repository = TaskRepository(
        listTasks: (_) async => TaskListResult(
          tasks: listed,
          totalCount: BigInt.from(listed.length),
        ),
        getTasks: (uuids) async {
          requested.add(uuids);
          return [
            for (final task in [hidden, blocker])
              if (uuids.contains(task.uuid)) task,
          ];
        },
      );
      return (repository, requested);
    }

    test('a pinned task and its dependencies survive a refresh', () async {
      final (repository, _) = repositoryListing([]);
      await repository.pinTask('hidden');
      expect(repository.findTaskByUuid('hidden'), hidden);
      expect(repository.findTaskByUuid('blocker'), blocker);

      await repository.refreshPendingTasks('');
      expect(repository.findTaskByUuid('hidden'), hidden);
      expect(repository.findTaskByUuid('blocker'), blocker);
      expect(repository.readyTasks, isEmpty);

      repository.unpinTask('hidden');
      await repository.refreshPendingTasks('');
      expect(repository.findTaskByUuid('hidden'), isNull);
    });

    test('a refresh keeps the tasks it is told to', () async {
      final (repository, _) = repositoryListing([]);
      await repository.refreshPendingTasks('', keep: {'blocker'});
      expect(repository.findTaskByUuid('blocker'), blocker);
    });

    test('listed tasks are not fetched again', () async {
      final (repository, requested) = repositoryListing([hidden, blocker]);
      await repository.refreshPendingTasks('', keep: {'hidden'});
      await repository.pinTask('hidden');
      expect(requested, isEmpty);
    });
  });

  test('mutations report a missing profile', () async {
    final repository = TaskRepository();
    const params = UpdateTaskParams(
      addTags: [],
      removeTags: [],
      removeAnnotations: [],
      addDepends: [],
      removeDepends: [],
      setUdas: [],
    );
    expect(await repository.markTaskDone('u'), 'No profile loaded');
    expect(await repository.deleteTask('u'), 'No profile loaded');
    expect(await repository.deleteTaskSingle('u'), 'No profile loaded');
    expect(await repository.deleteTaskSeries('u'), 'No profile loaded');
    expect(await repository.markTaskDoneSingle('u'), 'No profile loaded');
    expect(await repository.updateTask('u', params), 'No profile loaded');
    expect(await repository.setRecurrenceLimit(3), 'No profile loaded');
    expect(repository.recurrenceLimit, 1);
  });
}
