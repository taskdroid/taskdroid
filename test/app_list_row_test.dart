import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/widgets/common/app_list_row.dart';

import 'test_theme.dart';

Widget _host(Widget child) {
  return MaterialApp(
    theme: testTheme(),
    home: Scaffold(body: Column(children: [child])),
  );
}

/// A toggle row that owns its value, so taps can flip it.
class _ToggleHost extends StatefulWidget {
  const _ToggleHost();

  @override
  State<_ToggleHost> createState() => _ToggleHostState();
}

class _ToggleHostState extends State<_ToggleHost> {
  bool value = false;

  @override
  Widget build(BuildContext context) {
    return AppListRow.toggle(
      title: 'Dark theme',
      subtitle: 'Reduces eye strain',
      value: value,
      onChanged: (v) => setState(() => value = v),
    );
  }
}

void main() {
  testWidgets('tapping the row or the switch flips a toggle', (tester) async {
    await tester.pumpWidget(_host(const _ToggleHost()));
    bool switchValue() => tester.widget<Switch>(find.byType(Switch)).value;

    expect(switchValue(), isFalse);

    await tester.tap(find.text('Dark theme'));
    await tester.pump();
    expect(switchValue(), isTrue);

    await tester.tap(find.byType(Switch));
    await tester.pump();
    expect(switchValue(), isFalse);
  });

  testWidgets('a toggle with no onChanged ignores taps', (tester) async {
    await tester.pumpWidget(
      _host(
        const AppListRow.toggle(
          title: 'Calendar sync',
          value: false,
          onChanged: null,
        ),
      ),
    );

    await tester.tap(find.text('Calendar sync'));
    await tester.tap(find.byType(Switch));
    await tester.pump();

    expect(tester.widget<Switch>(find.byType(Switch)).value, isFalse);
    expect(tester.widget<InkWell>(find.byType(InkWell).first).onTap, isNull);
  });

}
