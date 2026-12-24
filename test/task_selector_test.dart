import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/task_selector.dart';

import 'test_task.dart';
import 'test_theme.dart';

class _StubRepository extends TaskRepository {
  _StubRepository(this.candidates);

  final List<TaskView> candidates;

  @override
  Future<List<TaskView>> loadOpenTasks() async => candidates;
}

TaskView _task(String uuid, String description, {String? project}) =>
    makeTask(uuid: uuid, description: description, project: project);

void main() {
  testWidgets('the dependency picker lists tasks and pops the tapped uuid', (
    tester,
  ) async {
    final state = TaskState(
      repository: _StubRepository([
        _task('uuid-a', 'Write the report', project: 'work'),
        _task('uuid-b', 'Buy milk'),
      ]),
    );
    String? picked;

    await tester.pumpWidget(
      ChangeNotifierProvider<TaskState>.value(
        value: state,
        child: MaterialApp(
          theme: testTheme(),
          home: Scaffold(
            body: Builder(
              builder: (context) => TextButton(
                onPressed: () async {
                  picked = await showAppSheet<String>(
                    context,
                    scrollControlled: true,
                    heightFactor: 0.8,
                    builder: (_) => const TaskSelector(excludedUuids: []),
                  );
                },
                child: const Text('open'),
              ),
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();

    expect(find.text('Select Dependency'), findsOneWidget);
    expect(find.text('Write the report'), findsOneWidget);
    expect(find.text('work'), findsOneWidget);
    expect(find.text('Buy milk'), findsOneWidget);

    await tester.tap(find.text('Write the report'));
    await tester.pumpAndSettle();

    expect(picked, 'uuid-a');
    expect(find.text('Select Dependency'), findsNothing);
  });

  testWidgets('the dependency picker says when tasks cannot be loaded', (
    tester,
  ) async {
    final state = TaskState(
      repository: TaskRepository(
        listTasks: (_) async => throw Exception('database is locked'),
      ),
    );
    await tester.pumpWidget(
      ChangeNotifierProvider<TaskState>.value(
        value: state,
        child: MaterialApp(
          theme: testTheme(),
          home: const Scaffold(body: TaskSelector(excludedUuids: [])),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Could not load your tasks'), findsOneWidget);
    expect(find.text('No matching tasks found'), findsNothing);
  });
}
