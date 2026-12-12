import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter/rendering.dart';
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

  testWidgets(
    'Import stacks both sources on one line each and ignores an empty '
    'Start Import',
    (tester) async {
      await _pumpPage(tester);

      await tester.tap(find.text('Import'));
      await tester.pumpAndSettle();

      // Stacked full width so neither label wraps to a second line.
      final pick = tester.getRect(find.text('Pick JSON File'));
      final paste = tester.getRect(find.text('Paste from Clipboard'));
      expect(paste.top, greaterThan(pick.bottom));
      for (final label in ['Pick JSON File', 'Paste from Clipboard']) {
        final paragraph = tester.renderObject<RenderParagraph>(
          find.text(label),
        );
        expect(
          paragraph.size.height,
          lessThan(paragraph.text.style!.fontSize! * 2),
        );
      }

      await tester.tap(find.text('Start Import'));
      await tester.pumpAndSettle();
      expect(find.byType(AlertDialog), findsNothing);
    },
  );
}
