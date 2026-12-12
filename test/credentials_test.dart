import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/views/credentials.dart';
import 'package:taskdroid/widgets/common/app_value_row.dart';
import 'package:taskdroid/widgets/server_test_result.dart';

import 'test_theme.dart';

Future<void> _pumpCredentials(WidgetTester tester) async {
  await tester.pumpWidget(
    MultiProvider(
      providers: [
        ChangeNotifierProvider<ProfileState>(create: (_) => ProfileState()),
        ChangeNotifierProvider<TaskState>(create: (_) => TaskState()),
      ],
      child: MaterialApp(theme: testTheme(), home: const CredentialsPage()),
    ),
  );
  await tester.pumpAndSettle();
}

final _profileRow = find.widgetWithText(AppValueRow, 'Profile');

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
    FlutterSecureStorage.setMockInitialValues({});
  });

  testWidgets('the profile picker is a row showing New profile', (
    tester,
  ) async {
    await _pumpCredentials(tester);

    expect(find.byType(DropdownButtonFormField<String>), findsNothing);
    expect(tester.widget<AppValueRow>(_profileRow).value, 'New profile');
  });

  testWidgets('tapping the profile row opens the Switch profile sheet', (
    tester,
  ) async {
    await _pumpCredentials(tester);

    await tester.tap(_profileRow);
    await tester.pumpAndSettle();

    final sheet = find.byType(BottomSheet);
    expect(
      find.descendant(of: sheet, matching: find.text('Switch profile')),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: sheet,
        matching: find.widgetWithText(ListTile, 'New profile'),
      ),
      findsOneWidget,
    );
  });

  testWidgets('Test Server with no URL shows the result box', (tester) async {
    await _pumpCredentials(tester);

    final button = find.text('Test Server');
    await tester.ensureVisible(button);
    await tester.tap(button);
    await tester.pumpAndSettle();

    final result = tester.widget<ServerTestResult>(
      find.byType(ServerTestResult),
    );
    expect(result.message, 'Please enter a server URL first');
    expect(result.success, isFalse);
  });
}
