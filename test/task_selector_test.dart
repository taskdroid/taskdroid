import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/task_selector.dart';

import 'test_theme.dart';

class _StubRepository extends TaskRepository {
  _StubRepository(this.candidates);

  final List<TaskView> candidates;

  @override
  List<TaskView> get dependencyCandidates => candidates;
}

TaskView _task(String uuid, String description, {String? project}) {
  return TaskView(
    uuid: uuid,
    description: description,
    status: TaskStatus.pending,
    project: project,
    priority: null,
    tags: const [],
    entry: '2026-01-01T00:00:00Z',
    modified: '2026-01-01T00:00:00Z',
    due: null,
    wait: null,
    start: null,
    end: null,
    scheduled: null,
    until: null,
    depends: const [],
    recurrence: null,
    annotations: const [],
    udas: const [],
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
}
