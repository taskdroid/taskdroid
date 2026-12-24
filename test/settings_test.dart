import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/views/settings.dart';
import 'package:taskdroid/widgets/common/app_list_row.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/common/app_value_row.dart';

import 'test_task.dart';
import 'test_theme.dart';

class _OneProfile extends ProfileState {
  @override
  Profile? get currentProfile =>
      Profile(id: 'p', name: 'P', uuid: '', secret: '', serverUrl: '');

  @override
  Future<void> setCalendarSyncForCurrentProfile(bool enabled) async {}
}

class _Tasks extends TaskState {
  _Tasks(this.openTasks);

  final Future<List<TaskView>> Function() openTasks;

  @override
  Future<void> loadProfile(Profile profile, {bool forceReload = false}) async {}

  @override
  Future<void> refreshPendingTasks() async {}

  @override
  Future<List<TaskView>> loadOpenTasks() => openTasks();
}

Future<AppState> _pumpSettings(
  WidgetTester tester, {
  ProfileState? profiles,
  TaskState? tasks,
}) async {
  final appState = AppState();
  await tester.pumpWidget(
    MultiProvider(
      providers: [
        ChangeNotifierProvider<AppState>.value(value: appState),
        ChangeNotifierProvider<ProfileState>(
          create: (_) => profiles ?? ProfileState(),
        ),
        ChangeNotifierProvider<TaskState>(create: (_) => tasks ?? TaskState()),
      ],
      child: MaterialApp(theme: testTheme(), home: const SettingsPage()),
    ),
  );
  await tester.pumpAndSettle();
  return appState;
}

void main() {
  setUp(() {
    // Start with swipe right on None so picking Delete is a real change.
    SharedPreferences.setMockInitialValues({
      'right_swipe_action': SwipeAction.none.index,
    });
    FlutterSecureStorage.setMockInitialValues({});
  });

  testWidgets(
    'with no profile, calendar sync is disabled and its rows hidden',
    (tester) async {
      await _pumpSettings(tester);

      final toggle = tester.widget<AppListRow>(
        find.widgetWithText(AppListRow, 'Calendar sync'),
      );
      expect(toggle.enabled, isFalse);
      expect(find.text('Select a profile first'), findsOneWidget);
      expect(find.widgetWithText(AppValueRow, 'Calendar'), findsNothing);
      expect(find.widgetWithText(AppValueRow, 'Reminder'), findsNothing);

      final recurring = tester.widget<AppValueRow>(
        find.widgetWithText(AppValueRow, 'Recurring instances ahead'),
      );
      expect(recurring.onTap, isNull);
      expect(recurring.value, '—');
    },
  );

  group('turning calendar sync on', () {
    Future<List<String>> turnOn(
      WidgetTester tester,
      Future<List<TaskView>> Function() openTasks, {
      bool calendarFails = false,
    }) async {
      final calls = <String>[];
      const channel = MethodChannel('org.taskdroid/calendar');
      final messenger = tester.binding.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(channel, (call) async {
        calls.add(call.method);
        if (call.method == 'requestPermissions') return true;
        if (calendarFails) throw PlatformException(code: 'SYNC_FAILED');
        return null;
      });
      addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
      await _pumpSettings(
        tester,
        profiles: _OneProfile(),
        tasks: _Tasks(openTasks),
      );
      await tester.tap(find.text('Calendar sync'));
      await tester.pumpAndSettle();
      return calls;
    }

    testWidgets('mirrors the open tasks', (tester) async {
      final calls = await turnOn(tester, () async => [makeTask()]);

      expect(calls, ['requestPermissions', 'batchSync']);
      expect(find.textContaining('Calendar sync enabled'), findsOneWidget);
    });

    testWidgets('leaves the calendar alone when the tasks cannot be read', (
      tester,
    ) async {
      final calls = await turnOn(tester, () async => throw Exception('no'));

      expect(calls, ['requestPermissions']);
      expect(find.textContaining('Could not read your tasks'), findsOneWidget);
    });

    testWidgets('says so when the calendar cannot be updated', (tester) async {
      await turnOn(tester, () async => [makeTask()], calendarFails: true);

      expect(
        find.textContaining('Could not update the calendar'),
        findsOneWidget,
      );
      expect(find.textContaining('Calendar sync enabled'), findsNothing);
    });
  });

  testWidgets('picking a swipe action from the sheet updates the row', (
    tester,
  ) async {
    final appState = await _pumpSettings(tester);
    final row = find.widgetWithText(AppValueRow, 'Swipe right');

    await tester.scrollUntilVisible(row, 100);
    expect(tester.widget<AppValueRow>(row).value, 'None');

    await tester.tap(row);
    await tester.pumpAndSettle();

    final sheet = find.byType(BottomSheet);
    expect(
      find.descendant(of: sheet, matching: find.byType(AppSheetHeader)),
      findsOneWidget,
    );
    for (final label in const ['None', 'Mark Done', 'Delete']) {
      expect(
        find.descendant(of: sheet, matching: find.text(label)),
        findsOneWidget,
      );
    }

    await tester.tap(find.descendant(of: sheet, matching: find.text('Delete')));
    await tester.pumpAndSettle();

    expect(find.byType(BottomSheet), findsNothing);
    expect(appState.rightSwipeAction, SwipeAction.delete);
    expect(tester.widget<AppValueRow>(row).value, 'Delete');
  });

  testWidgets('the recurring-instances sheet only saves 0 to 128', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: testTheme(),
        home: const Scaffold(body: RecurrenceLimitSheet(currentValue: 1)),
      ),
    );

    expect(find.text('Recurring instances'), findsOneWidget);
    expect(find.text('0–128, 0 turns generation off'), findsOneWidget);

    VoidCallback? save() => tester
        .widget<AppSheetActionBar>(find.byType(AppSheetActionBar))
        .onAction;

    await tester.enterText(find.byType(TextField), '200');
    await tester.pump();
    expect(save(), isNull);

    await tester.enterText(find.byType(TextField), 'abc');
    await tester.pump();
    expect(save(), isNull);

    await tester.enterText(find.byType(TextField), '5');
    await tester.pump();
    expect(save(), isNotNull);
  });
}
