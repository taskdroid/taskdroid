import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter/rendering.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/models/task_dates.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/views/task_detail.dart';
import 'package:taskdroid/theme/status_colors.dart';
import 'package:taskdroid/widgets/common/fade_slide_in.dart';
import 'package:taskdroid/widgets/common/priority_dot.dart';
import 'package:taskdroid/widgets/task_list.dart';

import 'test_task.dart';
import 'test_theme.dart';

TaskView _task({
  String uuid = 'uuid-1',
  String description = 'Review the pull request',
  String? project,
  String? priority,
  List<String> tags = const [],
  String? due,
  String? start,
  String? recurrence,
  double urgency = 1.0,
  bool isActive = false,
  bool isBlocked = false,
  bool isRecurringTemplate = false,
  bool isRecurringInstance = false,
}) => makeTask(
  uuid: uuid,
  description: description,
  project: project,
  priority: priority,
  tags: tags,
  due: due,
  start: start,
  recurrence: recurrence,
  urgency: urgency,
  isActive: isActive,
  isBlocked: isBlocked,
  isRecurringTemplate: isRecurringTemplate,
  isRecurringInstance: isRecurringInstance,
);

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
  setUp(() => SharedPreferences.setMockInitialValues({}));

  testWidgets('virtual tags never appear in task rows', (tester) async {
    final appState = AppState();
    final taskState = TaskState();
    final task = _task(
      tags: const [
        'home',
        'READY',
        'WAITING',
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

    expect(find.text('home'), findsOneWidget);
    expect(find.textContaining('READY'), findsNothing);
    expect(find.textContaining('WAITING'), findsNothing);
    expect(find.textContaining('ACTIVE'), findsNothing);
    expect(find.textContaining('BLOCKED'), findsNothing);
    expect(find.textContaining('INSTANCE'), findsNothing);
    expect(find.textContaining('PENDING'), findsNothing);
  });

  testWidgets('the meta line joins project and every tag, without a +', (
    tester,
  ) async {
    final appState = AppState();
    final taskState = TaskState();

    await tester.pumpWidget(
      _host(
        appState: appState,
        taskState: taskState,
        task: _task(project: 'work', tags: const ['a', 'b', 'c', 'd', 'e']),
      ),
    );
    await tester.pump();

    // Tags are told apart by colour, not a `+`, and the line ellipsizes
    // instead of capping the count.
    expect(find.text('work · a b c d e'), findsOneWidget);
  });

  testWidgets('a meta line too long for one line wraps to a second', (
    tester,
  ) async {
    // The test font draws each glyph as a 12 px square at labelMedium, so
    // this ~45-character line needs two lines on a 360 px phone but fits
    // in two.
    tester.view.physicalSize = const Size(360, 640);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);

    await tester.pumpWidget(
      _host(
        appState: AppState(),
        taskState: TaskState(),
        task: _task(
          project: 'work.planning',
          tags: const ['writing', 'q1', 'review'],
        ),
      ),
    );
    await tester.pump();

    final meta = find.text('work.planning · writing q1 review');
    final paragraph = tester.renderObject<RenderParagraph>(meta);
    expect(paragraph.didExceedMaxLines, isFalse);
    // It really did need the second line.
    final lineHeight =
        paragraph.text.style!.fontSize! * (paragraph.text.style!.height ?? 1);
    expect(tester.getSize(meta).height, greaterThan(lineHeight * 1.5));
  });

  testWidgets('a task without metadata shows no meta line', (tester) async {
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

    final colorScheme = Theme.of(tester.element(find.byType(TaskListItem)))
        .colorScheme;
    expect(
      _spanColor(tester, formatTaskDate(todayIso)),
      AppStatusColors.warning(colorScheme),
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

    expect(_spanColor(tester, formatTaskDate(yesterdayIso)), colorScheme.error);
  });

  testWidgets('in selection mode a row tap toggles selection, not detail', (
    tester,
  ) async {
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

  testWidgets('an active task leads its meta line with elapsed time and '
      'keeps its priority dot', (tester) async {
    final appState = AppState();
    final taskState = TaskState();
    final start = DateTime.now()
        .subtract(const Duration(minutes: 12, seconds: 5))
        .toUtc()
        .toIso8601String();

    await tester.pumpWidget(
      _host(
        appState: appState,
        taskState: taskState,
        task: _task(
          isActive: true,
          start: start,
          priority: 'H',
          project: 'work',
        ),
      ),
    );
    await tester.pump();

    expect(find.textContaining('12m · work'), findsOneWidget);
    expect(find.byIcon(Icons.play_arrow_rounded), findsOneWidget);
    final colorScheme = Theme.of(tester.element(find.byType(TaskListItem)))
        .colorScheme;
    expect(_spanColor(tester, '12m'), colorScheme.primary);
    expect(find.byType(PriorityDot), findsOneWidget);
  });

  testWidgets('urgency is a pill tinted by level', (tester) async {
    final appState = AppState();
    final taskState = TaskState();

    Future<Color?> pillColor(double urgency) async {
      await tester.pumpWidget(
        _host(
          appState: appState,
          taskState: taskState,
          task: _task(urgency: urgency),
        ),
      );
      await tester.pump();
      expect(find.byKey(const ValueKey('urgency-pill')), findsOneWidget);
      return tester
          .widget<Text>(find.text(urgency.toStringAsFixed(1)))
          .style
          ?.color;
    }

    final high = await pillColor(25.8);
    final colorScheme = Theme.of(tester.element(find.byType(TaskListItem)))
        .colorScheme;
    expect(high, colorScheme.error);
    expect(await pillColor(12.0), AppStatusColors.warning(colorScheme));
    expect(await pillColor(1.0), colorScheme.onSurfaceVariant);
  });

  test('high and medium priority use different colours in both themes', () {
    for (final brightness in Brightness.values) {
      final scheme = ColorScheme.fromSeed(
        seedColor: const Color(0xFF4F46E5),
        brightness: brightness,
      );
      final high = AppStatusColors.priority('H', scheme);
      final medium = AppStatusColors.priority('M', scheme);
      final low = AppStatusColors.priority('L', scheme);
      expect({high, medium, low}.length, 3);
      expect(AppStatusColors.priority(null, scheme), isNull);
    }
  });

  testWidgets('asks for more only when a row near the end is built', (
    tester,
  ) async {
    var calls = 0;
    Future<void> pump({required bool hasMore}) => tester.pumpWidget(
      MaterialApp(
        theme: testTheme(),
        home: MultiProvider(
          providers: [
            ChangeNotifierProvider<AppState>(create: (_) => AppState()),
            ChangeNotifierProvider<TaskState>(create: (_) => TaskState()),
          ],
          child: Scaffold(
            body: TaskListView(
              tasks: [
                for (var i = 0; i < 100; i++)
                  _task(uuid: 'uuid-$i', description: 'T$i'),
              ],
              onRefresh: () async {},
              hasMore: hasMore,
              onLoadMore: () => calls++,
            ),
          ),
        ),
      ),
    );

    await pump(hasMore: true);
    await tester.pump(const Duration(seconds: 1));
    expect(calls, 0);

    await tester.drag(find.byType(CustomScrollView), const Offset(0, -20000));
    await tester.pump();
    expect(calls, greaterThan(0));

    calls = 0;
    await pump(hasMore: false);
    await tester.pump(const Duration(seconds: 1));
    expect(calls, 0);
    expect(find.byType(CircularProgressIndicator), findsNothing);
  });

  testWidgets('scrolling back to the top does not replay row entrances', (
    tester,
  ) async {
    final tasks = [
      for (var i = 0; i < 60; i++) _task(uuid: 'uuid-$i', description: 'T$i'),
    ];
    await tester.pumpWidget(
      MaterialApp(
        theme: testTheme(),
        home: MultiProvider(
          providers: [
            ChangeNotifierProvider<AppState>(create: (_) => AppState()),
            ChangeNotifierProvider<TaskState>(create: (_) => TaskState()),
          ],
          child: Scaffold(
            body: TaskListView(tasks: tasks, onRefresh: () async {}),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Far enough that the first rows leave the cache and are disposed.
    await tester.drag(find.byType(CustomScrollView), const Offset(0, -3000));
    await tester.pumpAndSettle();
    expect(find.text('T0'), findsNothing);
    await tester.drag(find.byType(CustomScrollView), const Offset(0, 3000));
    await tester.pump();

    expect(find.text('T0'), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(FadeSlideIn),
        matching: find.byType(FadeTransition),
      ),
      findsNothing,
    );
  });
}

/// The colour of the meta-line span whose text is exactly [text].
Color? _spanColor(WidgetTester tester, String text) {
  for (final widget in tester.widgetList<Text>(find.byType(Text))) {
    final span = widget.textSpan;
    if (span == null) continue;
    Color? found;
    span.visitChildren((child) {
      if (child is TextSpan && child.text == text) {
        found = child.style?.color;
        return false;
      }
      return true;
    });
    if (found != null) return found;
  }
  return null;
}
