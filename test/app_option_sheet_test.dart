import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

import 'test_theme.dart';

void main() {
  testWidgets('pops with the tapped value; disabled rows ignore taps', (
    tester,
  ) async {
    String? picked = 'unset';
    await tester.pumpWidget(
      MaterialApp(
        theme: testTheme(),
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              onPressed: () async {
                picked = await showAppOptionSheet<String>(
                  context,
                  title: 'Pick',
                  options: const [
                    AppSheetOption(value: 'a', title: 'Alpha', selected: true),
                    AppSheetOption(value: 'b', title: 'Beta', enabled: false),
                    AppSheetOption(value: 'c', title: 'Gamma'),
                  ],
                );
              },
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.byIcon(Icons.check), findsOneWidget);

    await tester.tap(find.text('Beta'));
    await tester.pumpAndSettle();
    expect(find.text('Pick'), findsOneWidget);

    await tester.tap(find.text('Gamma'));
    await tester.pumpAndSettle();
    expect(picked, 'c');
  });
}
