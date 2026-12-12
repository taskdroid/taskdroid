import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/models/task_update.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/widgets/task_editor.dart';

TaskView _task({
  String? project = 'work',
  String? priority = 'H',
  List<String> tags = const ['a'],
  String? due,
  List<UdaPair> udas = const [],
}) {
  return TaskView(
    uuid: 'uuid-1',
    description: 'Write the report',
    status: TaskStatus.pending,
    project: project,
    priority: priority,
    tags: tags,
    entry: '2026-01-01T00:00:00Z',
    modified: '2026-01-01T00:00:00Z',
    due: due,
    wait: null,
    start: null,
    end: null,
    scheduled: null,
    until: null,
    depends: const [],
    recurrence: null,
    annotations: const [],
    udas: udas,
    urgency: 1.0,
    isActive: false,
    isBlocked: false,
    isBlocking: false,
    isWaiting: false,
    parentUuid: null,
    recurrenceIndex: null,
    isRecurringTemplate: false,
    isRecurringInstance: false,
    seriesRootUuid: null,
  );
}

/// An editor result that echoes [task] back unchanged, with overrides.
TaskEditorResult _result(
  TaskView task, {
  String? description,
  String? project,
  String? priority,
  bool clearPriority = false,
  List<String>? tags,
  DateTime? due,
  bool clearDue = false,
  List<UdaPair>? udas,
}) {
  return TaskEditorResult(
    description: description ?? task.description,
    project: project ?? task.project,
    priority: clearPriority ? null : (priority ?? task.priority),
    tags: tags ?? task.tags,
    due: clearDue
        ? null
        : (due ?? (task.due == null ? null : DateTime.parse(task.due!))),
    wait: null,
    scheduled: null,
    until: null,
    recurrence: task.recurrence,
    dependencies: task.depends,
    udas: udas ?? task.udas,
  );
}

void _expectNoScalars(UpdateTaskParams p) {
  expect(p.description, isNull);
  expect(p.status, isNull);
  expect(p.project, isNull);
  expect(p.priority, isNull);
  expect(p.due, isNull);
  expect(p.wait, isNull);
  expect(p.scheduled, isNull);
  expect(p.recurrence, isNull);
  expect(p.until, isNull);
  expect(p.addAnnotation, isNull);
  expect(p.start, isNull);
}

void _expectNoLists(UpdateTaskParams p) {
  expect(p.addTags, isEmpty);
  expect(p.removeTags, isEmpty);
  expect(p.removeAnnotations, isEmpty);
  expect(p.addDepends, isEmpty);
  expect(p.removeDepends, isEmpty);
  expect(p.setUdas, isEmpty);
}

void main() {
  group('emptyUpdateParams', () {
    test('leaves every field no-op', () {
      final p = emptyUpdateParams();
      _expectNoScalars(p);
      _expectNoLists(p);
    });

    test('start: true sets only start', () {
      final p = emptyUpdateParams(start: true);
      expect(p.start, isTrue);
      expect(p.description, isNull);
      expect(p.addAnnotation, isNull);
      expect(p.due, isNull);
      _expectNoLists(p);
    });

    test('annotation overrides land in their fields', () {
      expect(emptyUpdateParams(addAnnotation: 'hi').addAnnotation, 'hi');
      expect(emptyUpdateParams(removeAnnotations: ['e']).removeAnnotations, [
        'e',
      ]);
    });
  });

  group('updateParamsFromEditor', () {
    test('an unchanged result yields null scalars and empty lists', () {
      final task = _task(due: '2026-11-17T09:00:00.000Z');
      final p = updateParamsFromEditor(task, _result(task));
      _expectNoScalars(p);
      _expectNoLists(p);
    });

    test('unchanged null priority and RFC3339 due stay null', () {
      final task = _task(priority: null, due: '2026-11-17T09:00:00+00:00');
      final p = updateParamsFromEditor(task, _result(task));
      _expectNoScalars(p);
      _expectNoLists(p);
    });

    test('added and removed tags land in addTags and removeTags', () {
      final task = _task(tags: const ['a', 'b']);
      final p = updateParamsFromEditor(task, _result(task, tags: ['b', 'c']));
      expect(p.addTags, ['c']);
      expect(p.removeTags, ['a']);
    });

    test('clearing a due date sends an empty string', () {
      final task = _task(due: '2026-11-17T09:00:00.000Z');
      final p = updateParamsFromEditor(task, _result(task, clearDue: true));
      expect(p.due, '');
    });

    test('clearing priority sends an empty string', () {
      final task = _task(priority: 'H');
      final p = updateParamsFromEditor(
        task,
        _result(task, clearPriority: true),
      );
      expect(p.priority, '');
    });

    test('removing a UDA sends it with an empty value', () {
      final task = _task(
        udas: const [UdaPair(key: 'estimate', value: '3')],
      );
      final p = updateParamsFromEditor(task, _result(task, udas: []));
      expect(p.setUdas, [const UdaPair(key: 'estimate', value: '')]);
    });

    test('recur and until UDAs on the original are not echoed back', () {
      final task = _task(
        udas: const [
          UdaPair(key: 'recur', value: 'weekly'),
          UdaPair(key: 'until', value: '2027-01-01'),
        ],
      );
      final p = updateParamsFromEditor(task, _result(task, udas: []));
      expect(p.setUdas, isEmpty);
    });
  });
}
