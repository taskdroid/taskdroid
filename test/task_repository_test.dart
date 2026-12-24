import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/models/task_queue_view.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/src/rust/api.dart';

import 'test_task.dart';

TaskView _task({required String uuid, required String description}) =>
    makeTask(uuid: uuid, description: description);

/// Task source whose `listQueues` answers only when the test says so.
class _DelayedTaskSource {
  final List<String?> searches = [];
  final List<Completer<QueuePages>> _pending = [];

  Future<QueuePages> list(String? searchTerm, QueueLimits limits) {
    searches.add(searchTerm);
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

Future<void> _settle() => Future<void>.delayed(Duration.zero);

void main() {
  test('a superseded load resolves only after the queued reload', () async {
    final source = _DelayedTaskSource();
    final repository = TaskRepository(listQueues: source.list);

    var firstFinished = false;
    final first = repository
        .refreshPendingTasks('first')
        .whenComplete(() => firstFinished = true);

    await _settle();
    expect(source.searches, hasLength(1));
    expect(source.searches.single, 'first');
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
    expect(source.searches, hasLength(2));
    expect(source.searches.last, 'second');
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
    final repository = TaskRepository(listQueues: source.list);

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
        listQueues: (_, _) async => QueuePages(
          ready: pageOf(listed),
          waiting: pageOf(const []),
          scheduled: pageOf(const []),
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

  group('paging', () {
    List<TaskView> tasks(int count) => [
      for (var i = 0; i < count; i++) makeTask(uuid: 't$i'),
    ];
    const ready = TaskQueueView.ready;

    test('loads a page at a time until the queue is complete', () async {
      final store = FakeTaskStore([
        ...tasks(250),
        makeTask(uuid: 'w', isWaiting: true),
      ]);
      final repository = store.repository;
      await repository.refreshPendingTasks('');

      expect(repository.readyTasks, hasLength(100));
      expect(repository.queuePage(ready).total, 250);
      expect(repository.waitingTasks.single.uuid, 'w');

      expect(await repository.loadMore(ready), isTrue);
      expect(await repository.loadMore(ready), isTrue);
      expect(repository.readyTasks.map((task) => task.uuid), [
        for (var i = 0; i < 250; i++) 't$i',
      ]);
      expect(await repository.loadMore(ready), isFalse);
      expect(store.pages, [(100, 100), (200, 100)]);
    });

    test(
      'a refresh reloads what was loaded; a new search starts over',
      () async {
        final store = FakeTaskStore(tasks(250));
        final repository = store.repository;
        await repository.refreshPendingTasks('');
        await repository.loadMore(ready);
        await repository.refreshPendingTasks('');
        expect(repository.readyTasks, hasLength(200));
        await repository.refreshPendingTasks('milk');
        expect(repository.readyTasks, hasLength(100));
        expect(store.readyLimits, [100, 200, 100]);
      },
    );

    test('a queue that changed since the last page is loaded again', () async {
      final store = FakeTaskStore(tasks(250));
      final repository = store.repository;
      await repository.refreshPendingTasks('');
      // Without a reload, offset 100 would now skip t100.
      store.tasks = store.tasks.skip(1).toList();

      await repository.loadMore(ready);

      expect(repository.readyTasks.map((task) => task.uuid), [
        for (var i = 1; i <= 200; i++) 't$i',
      ]);
      expect(repository.queuePage(ready).total, 249);
    });

    test('a page that arrives after a refresh is dropped', () async {
      final page = Completer<TaskListResult>();
      final store = FakeTaskStore(tasks(150));
      final repository = TaskRepository(
        listQueues: (_, limits) async => QueuePages(
          ready: pageOf(store.tasks, limit: limits.ready.toInt()),
          waiting: pageOf(const []),
          scheduled: pageOf(const []),
        ),
        listTasks: (_) => page.future,
      );
      await repository.refreshPendingTasks('');
      final more = repository.loadMore(ready);
      await repository.refreshPendingTasks('milk');
      page.complete(pageOf(store.tasks, offset: 100));

      expect(await more, isFalse);
      expect(repository.readyTasks, hasLength(100));
    });

    test('a search that names a status loads one list across queues', () async {
      final store = FakeTaskStore([
        ...tasks(150),
        makeTask(uuid: 'done', status: TaskStatus.completed),
      ]);
      final repository = store.repository;
      await repository.refreshPendingTasks('status:completed');
      expect(store.readyLimits, isEmpty);
      expect(repository.pageFor(TaskQueueView.waiting).tasks, hasLength(100));
      expect(await repository.loadMore(TaskQueueView.waiting), isTrue);
      expect(repository.allTasks.last.uuid, 'done');
    });
  });

  test('loadOpenTasks throws rather than report no tasks', () async {
    final failing = TaskRepository(
      listTasks: (_) async => throw Exception('database is locked'),
    );
    await expectLater(failing.loadOpenTasks(), throwsException);
    await expectLater(TaskRepository().loadOpenTasks(), throwsStateError);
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
