import 'dart:math';

import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/src/rust/api.dart';

/// Builds a [TaskView] with neutral defaults for tests.
TaskView makeTask({
  String uuid = 'uuid-1',
  String description = 'task',
  TaskStatus status = TaskStatus.pending,
  String? project,
  String? priority,
  List<String> tags = const [],
  String? due,
  String? wait,
  String? start,
  String? end,
  String? scheduled,
  String? until,
  List<String> depends = const [],
  String? recurrence,
  List<TaskAnnotation> annotations = const [],
  List<UdaPair> udas = const [],
  double urgency = 1.0,
  bool isActive = false,
  bool isBlocked = false,
  bool isBlocking = false,
  bool isWaiting = false,
  String? parentUuid,
  BigInt? recurrenceIndex,
  bool isRecurringTemplate = false,
  bool isRecurringInstance = false,
  String? seriesRootUuid,
}) {
  return TaskView(
    uuid: uuid,
    description: description,
    status: status,
    project: project,
    priority: priority,
    tags: tags,
    entry: '2026-01-01T00:00:00Z',
    modified: '2026-01-01T00:00:00Z',
    due: due,
    wait: wait,
    start: start,
    end: end,
    scheduled: scheduled,
    until: until,
    depends: depends,
    recurrence: recurrence,
    annotations: annotations,
    udas: udas,
    urgency: urgency,
    isActive: isActive,
    isBlocked: isBlocked,
    isBlocking: isBlocking,
    isWaiting: isWaiting,
    parentUuid: parentUuid,
    recurrenceIndex: recurrenceIndex,
    isRecurringTemplate: isRecurringTemplate,
    isRecurringInstance: isRecurringInstance,
    seriesRootUuid: seriesRootUuid,
  );
}

/// One page out of [tasks], as Rust would return it.
TaskListResult pageOf(List<TaskView> tasks, {int offset = 0, int? limit}) =>
    TaskListResult(
      tasks: tasks.skip(offset).take(limit ?? tasks.length).toList(),
      totalCount: BigInt.from(tasks.length),
    );

/// A fixed set of tasks behind the calls [TaskRepository] makes. Only splits
/// and pages them: searches match everything.
class FakeTaskStore {
  FakeTaskStore(this.tasks);

  List<TaskView> tasks;

  /// The limit of every `listQueues` call, for the ready queue.
  final List<int> readyLimits = [];

  /// The offset and limit of every `listTasks` call.
  final List<(int, int)> pages = [];

  late final repository = TaskRepository(
    listQueues: (_, limits) async {
      readyLimits.add(limits.ready.toInt());
      return QueuePages(
        ready: pageOf(_in(TaskQueue.ready), limit: limits.ready.toInt()),
        waiting: pageOf(_in(TaskQueue.waiting), limit: limits.waiting.toInt()),
        scheduled: pageOf(
          _in(TaskQueue.scheduled),
          limit: limits.scheduled.toInt(),
        ),
      );
    },
    listTasks: (filter) async {
      final queue = filter.queue;
      final offset = filter.offset.toInt();
      final limit = min(filter.limit.toInt(), 1 << 30);
      pages.add((offset, limit));
      return pageOf(
        queue == null ? tasks : _in(queue),
        offset: offset,
        limit: limit,
      );
    },
    getTasks: (uuids) async =>
        tasks.where((task) => uuids.contains(task.uuid)).toList(),
  );

  List<TaskView> _in(TaskQueue queue) {
    final now = DateTime.now().toUtc();
    return [
      for (final task in tasks)
        if (task.status == TaskStatus.pending &&
            queue ==
                (task.isWaitingAt(now)
                    ? TaskQueue.waiting
                    : task.isScheduledForFuture(now)
                    ? TaskQueue.scheduled
                    : TaskQueue.ready))
          task,
    ];
  }
}
