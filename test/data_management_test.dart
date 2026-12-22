import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/services/task_repository.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/views/data_management.dart';

import 'test_theme.dart';

Future<void> _pumpPage(WidgetTester tester) async {
  final taskState = TaskState(
    repository: TaskRepository(
      listTasks: (_) async =>
          TaskListResult(tasks: const [], totalCount: BigInt.zero),
    ),
  );
  await tester.pumpWidget(
    MultiProvider(
      providers: [
        ChangeNotifierProvider<TaskState>.value(value: taskState),
        ChangeNotifierProvider<ProfileState>(create: (_) => ProfileState()),
      ],
      child: MaterialApp(theme: testTheme(), home: const DataManagementPage()),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
    FlutterSecureStorage.setMockInitialValues({});
  });

  testWidgets('empty Start Import does not open confirmation dialog', (
    tester,
  ) async {
    await _pumpPage(tester);

    await tester.tap(find.text('Import'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Start Import'));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
  });
}
