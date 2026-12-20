import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/models/task_dates.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/views/task_detail.dart';

import 'test_task.dart';
import 'test_theme.dart';

TaskView _task({
  String uuid = 'uuid-1',
  String description = 'Review the pull request',
  String? project,
  String? priority,
  List<String> tags = const [],
  String? due,
  List<String> depends = const [],
  List<TaskAnnotation> annotations = const [],
  List<UdaPair> udas = const [],
  bool isActive = false,
}) => makeTask(
  uuid: uuid,
  description: description,
  project: project,
  priority: priority,
  tags: tags,
  due: due,
  depends: depends,
  annotations: annotations,
  udas: udas,
  isActive: isActive,
);

/// A [TaskState] whose store holds [tasks].
Future<TaskState> _state(List<TaskView> tasks) async {
  final state = TaskState(
    repository: TaskRepository(
      listTasks: (_) async =>
          TaskListResult(tasks: tasks, totalCount: BigInt.from(tasks.length)),
    ),
  );
  await state.refreshPendingTasks();
  return state;
}

Widget _host(TaskState taskState, Widget child, {ProfileState? profiles}) {
  // Providers sit above MaterialApp so pushed routes can read them too.
  return MultiProvider(
    providers: [
      ChangeNotifierProvider<TaskState>.value(value: taskState),
      if (profiles != null)
        ChangeNotifierProvider<ProfileState>.value(value: profiles),
    ],
    child: MaterialApp(theme: testTheme(), home: child),
  );
}

Future<void> _pumpView(WidgetTester tester, TaskView task) async {
  final state = await _state([task]);
  await tester.pumpWidget(
    _host(state, TaskDetailView(task: task, isCalendarSyncEnabled: false)),
  );
  await tester.pump();
}

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
    FlutterSecureStorage.setMockInitialValues({});
  });

  testWidgets('an overdue due date is tinted error', (tester) async {
    final yesterday = DateTime.now()
        .subtract(const Duration(days: 1))
        .toIso8601String();
    await _pumpView(tester, _task(due: yesterday));

    final text = tester.widget<Text>(find.text(formatTaskDateTime(yesterday)));
    expect(text.style?.color, testTheme().colorScheme.error);
  });

  testWidgets('custom attributes are collapsed until tapped', (tester) async {
    await _pumpView(
      tester,
      _task(
        udas: const [UdaPair(key: 'estimate', value: '3')],
      ),
    );
    expect(find.text('estimate'), findsNothing);

    await tester.scrollUntilVisible(find.text('Custom attributes'), 100);
    await tester.tap(find.text('Custom attributes'));
    await tester.pumpAndSettle();
    expect(find.text('estimate'), findsOneWidget);
    expect(find.text('3'), findsOneWidget);
  });

  testWidgets('tapping a Blocked by row opens that task', (tester) async {
    final dependency = _task(uuid: 'uuid-dep', description: 'Write tests');
    final task = _task(depends: const ['uuid-dep']);
    final state = await _state([task, dependency]);
    final profiles = ProfileState();

    await tester.pumpWidget(
      _host(
        state,
        TaskDetailView(task: task, isCalendarSyncEnabled: false),
        profiles: profiles,
      ),
    );
    await tester.pump();

    expect(find.text('Blocked by'), findsOneWidget);
    expect(find.text('Write tests'), findsOneWidget);

    await tester.tap(find.text('Write tests'));
    await tester.pumpAndSettle();

    expect(find.byType(TaskDetailPage), findsOneWidget);
    expect(find.text('Write tests'), findsOneWidget);
  });

  testWidgets('a missing task shows the not-found state', (tester) async {
    final state = await _state([]);
    await tester.pumpWidget(
      _host(
        state,
        const TaskDetailPage(taskUuid: 'missing'),
        profiles: ProfileState(),
      ),
    );
    await tester.pump();

    expect(find.text('Task not found'), findsOneWidget);
    expect(find.text('Go Back'), findsOneWidget);
  });
}
