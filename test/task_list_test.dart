import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/models/task_dates.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/views/task_detail.dart';
import 'package:taskdroid/widgets/task_list.dart';

import 'test_theme.dart';

TaskView _task({
  String uuid = 'uuid-1',
  String description = 'Review the pull request',
  String? project,
  String? priority,
  List<String> tags = const [],
  String? due,
  String? recurrence,
  double urgency = 1.0,
  bool isActive = false,
  bool isBlocked = false,
  bool isRecurringTemplate = false,
  bool isRecurringInstance = false,
}) {
  return TaskView(
    uuid: uuid,
    description: description,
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
    recurrence: recurrence,
    annotations: const [],
    udas: const [],
    urgency: urgency,
    isActive: isActive,
    isBlocked: isBlocked,
    isBlocking: false,
    isWaiting: false,
    parentUuid: null,
    recurrenceIndex: null,
    isRecurringTemplate: isRecurringTemplate,
    isRecurringInstance: isRecurringInstance,
    seriesRootUuid: null,
  );
}

Widget _host({
  required AppState appState,
  required TaskState taskState,
  required TaskView task,
}) {
  return MaterialApp(
    theme: testTheme(),
    home: MultiProvider(
      providers: [
        ChangeNotifierProvider<AppState>.value(value: appState),
        ChangeNotifierProvider<TaskState>.value(value: taskState),
      ],
      child: Scaffold(
        body: ListView(children: [TaskListItem(task: task)]),
      ),
    ),
  );
}

void main() {
  testWidgets('virtual tags stay hidden and only state tags can be shown', (
    tester,
  ) async {
    SharedPreferences.setMockInitialValues({});
    final appState = AppState();
    final taskState = TaskState();
    final task = _task(
      tags: const [
        'home',
        'READY',
        'WAITING',
        'SCHEDULED',
        'ACTIVE',
        'BLOCKED',
        'INSTANCE',
        'PENDING',
      ],
    );

    await tester.pumpWidget(
      _host(appState: appState, taskState: taskState, task: task),
    );
    await tester.pump();

    // Default: only the real tag is listed.
    expect(find.text('+home'), findsOneWidget);
    expect(find.textContaining('READY'), findsNothing);
    expect(find.textContaining('BLOCKED'), findsNothing);
    expect(find.textContaining('INSTANCE'), findsNothing);

    await appState.setShowBuiltinTagsInTaskList(true);
    await tester.pump();

    // Setting on: state tags are revealed after the real tag; the row shows at
    // most three tags plus a count, so ACTIVE folds into "+2 more".
    expect(
      find.text('+home · +READY · +WAITING · +2 more'),
      findsOneWidget,
    );
    expect(find.textContaining('BLOCKED'), findsNothing);
    expect(find.textContaining('INSTANCE'), findsNothing);
    expect(find.textContaining('PENDING'), findsNothing);

    await appState.setShowBuiltinTagsInTaskList(false);
    await tester.pump();

    expect(find.text('+home'), findsOneWidget);
    expect(find.textContaining('READY'), findsNothing);
  });

  testWidgets('the meta line joins project and the first three tags', (
    tester,
  ) async {
    SharedPreferences.setMockInitialValues({});
    final appState = AppState();
    final taskState = TaskState();

    await tester.pumpWidget(
      _host(
        appState: appState,
        taskState: taskState,
        task: _task(
          project: 'work',
          tags: const ['a', 'b', 'c', 'd', 'e'],
        ),
      ),
    );
    await tester.pump();

    expect(find.text('work · +a · +b · +c · +2 more'), findsOneWidget);
  });

  testWidgets('a task without metadata shows no meta line', (tester) async {
    SharedPreferences.setMockInitialValues({});
    final appState = AppState();
    final taskState = TaskState();

    await tester.pumpWidget(
      _host(appState: appState, taskState: taskState, task: _task()),
    );
    await tester.pump();

    expect(find.text('No metadata'), findsNothing);
    expect(find.textContaining(' · '), findsNothing);
  });

  testWidgets('due dates are tinted by calendar day', (tester) async {
    SharedPreferences.setMockInitialValues({});
    final appState = AppState();
    final taskState = TaskState();
    final now = DateTime.now();
    final today = DateTime(now.year, now.month, now.day);
    final todayIso = today.toUtc().toIso8601String();

    await tester.pumpWidget(
      _host(
        appState: appState,
        taskState: taskState,
        task: _task(due: todayIso),
      ),
    );
    await tester.pump();

    final colorScheme = Theme.of(
      tester.element(find.byType(TaskListItem)),
    ).colorScheme;
    expect(
      tester.widget<Text>(find.text(formatTaskDate(todayIso))).style?.color,
      colorScheme.primary,
    );

    final yesterdayIso = today
        .subtract(const Duration(days: 1))
        .toUtc()
        .toIso8601String();
    await tester.pumpWidget(
      _host(
        appState: appState,
        taskState: taskState,
        task: _task(due: yesterdayIso),
      ),
    );
    await tester.pump();

    expect(
      tester
          .widget<Text>(find.text(formatTaskDate(yesterdayIso)))
          .style
          ?.color,
      colorScheme.error,
    );
  });

  testWidgets('in selection mode a row tap toggles selection, not detail', (
    tester,
  ) async {
    SharedPreferences.setMockInitialValues({});
    final appState = AppState();
    final taskState = TaskState();
    taskState.toggleTaskSelection('other-uuid');

    await tester.pumpWidget(
      _host(appState: appState, taskState: taskState, task: _task()),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byType(TaskListItem));
    await tester.pumpAndSettle();

    expect(taskState.selectedTaskUuids.contains('uuid-1'), isTrue);
    expect(find.byType(TaskDetailPage), findsNothing);
  });

  testWidgets('an active task shows a play mark', (tester) async {
    SharedPreferences.setMockInitialValues({});
    final appState = AppState();
    final taskState = TaskState();

    await tester.pumpWidget(
      _host(
        appState: appState,
        taskState: taskState,
        task: _task(isActive: true),
      ),
    );
    await tester.pump();

    expect(find.byIcon(Icons.play_arrow_rounded), findsOneWidget);
  });
}
