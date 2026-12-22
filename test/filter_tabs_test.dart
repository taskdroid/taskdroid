import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/widgets/filter_tabs.dart';

import 'test_theme.dart';

/// A [TaskState] holding tabs [names], with the first one active.
///
/// Tabs are seeded through [TaskState.addFilterTab]: loading them from
/// SharedPreferences only happens inside `loadProfile`, which needs the Rust
/// store.
Future<TaskState> _stateWithTabs(List<String> names) async {
  final state = TaskState();
  for (final name in names) {
    await state.addFilterTab(name);
  }
  await state.switchToTab(state.filterTabs.first.id);
  return state;
}

Widget _host(TaskState state) {
  return ChangeNotifierProvider<TaskState>.value(
    value: state,
    child: MaterialApp(
      theme: testTheme(),
      home: const Scaffold(body: FilterTabsRow()),
    ),
  );
}

Color? _indicatorColor(WidgetTester tester, String name) {
  final tab = find.ancestor(
    of: find.text(name),
    matching: find.byType(IntrinsicWidth),
  );
  final indicator = tester.widget<AnimatedContainer>(
    find.descendant(of: tab, matching: find.byType(AnimatedContainer)),
  );
  return (indicator.decoration! as ShapeDecoration).color;
}

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  testWidgets('every tab renders and only the active one is underlined', (
    tester,
  ) async {
    final state = await _stateWithTabs(['Work', 'Home', 'Errands']);
    await tester.pumpWidget(_host(state));
    await tester.pumpAndSettle();

    expect(find.text('Work'), findsOneWidget);
    expect(find.text('Home'), findsOneWidget);
    expect(find.text('Errands'), findsOneWidget);

    final primary = testTheme().colorScheme.primary;
    expect(_indicatorColor(tester, 'Work'), primary);
    expect(_indicatorColor(tester, 'Home'), Colors.transparent);
    expect(_indicatorColor(tester, 'Errands'), Colors.transparent);
  });

  testWidgets('tapping an inactive tab makes it current', (tester) async {
    final state = await _stateWithTabs(['Work', 'Home']);
    await tester.pumpWidget(_host(state));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Home'));
    await tester.pumpAndSettle();

    expect(state.currentTab?.name, 'Home');
    expect(_indicatorColor(tester, 'Home'), testTheme().colorScheme.primary);
  });

  testWidgets('the New tab button opens a sheet that creates the tab', (
    tester,
  ) async {
    final state = await _stateWithTabs(['Work']);
    await tester.pumpWidget(_host(state));
    await tester.pumpAndSettle();

    expect(find.byTooltip('New tab'), findsOneWidget);
    await tester.tap(find.byTooltip('New tab'));
    await tester.pumpAndSettle();

    expect(find.byType(BottomSheet), findsOneWidget);
    expect(find.byType(AlertDialog), findsNothing);
    expect(
      find.descendant(
        of: find.byType(BottomSheet),
        matching: find.text('New tab'),
      ),
      findsOneWidget,
    );
    expect(find.text('e.g. Work, Errands'), findsOneWidget);
    expect(_createButton(tester, 'Create').onPressed, isNull);

    await tester.enterText(find.byType(TextField), '  Errands  ');
    await tester.pump();
    expect(_createButton(tester, 'Create').onPressed, isNotNull);

    await tester.tap(find.text('Create'));
    await tester.pumpAndSettle();

    expect(find.byType(BottomSheet), findsNothing);
    expect(state.filterTabs.map((tab) => tab.name), ['Work', 'Errands']);
    expect(find.text('Errands'), findsOneWidget);
  });

  testWidgets('Rename tab opens a prefilled sheet and renames the tab', (
    tester,
  ) async {
    final state = await _stateWithTabs(['Work', 'Home']);
    await tester.pumpWidget(_host(state));
    await tester.pumpAndSettle();

    await tester.longPress(find.text('Home'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Rename tab'));
    await tester.pumpAndSettle();

    expect(find.byType(AlertDialog), findsNothing);
    expect(find.byType(BottomSheet), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(BottomSheet),
        matching: find.text('Rename tab'),
      ),
      findsOneWidget,
    );
    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.controller!.text, 'Home');
    expect(
      field.controller!.selection,
      const TextSelection(baseOffset: 0, extentOffset: 4),
    );

    await tester.enterText(find.byType(TextField), 'Household');
    await tester.pump();
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();

    expect(find.byType(BottomSheet), findsNothing);
    expect(state.filterTabs.map((tab) => tab.name), ['Work', 'Household']);
    expect(find.text('Household'), findsOneWidget);
  });
}

FilledButton _createButton(WidgetTester tester, String label) {
  return tester.widget<FilledButton>(
    find.ancestor(of: find.text(label), matching: find.byType(FilledButton)),
  );
}
