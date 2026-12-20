import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

import 'test_theme.dart';

void main() {
  testWidgets('showAppSheet lifts the sheet above the keyboard', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(400, 800);
    tester.view.devicePixelRatio = 1.0;
    tester.view.viewInsets = const FakeViewPadding(bottom: 300);
    addTearDown(tester.view.reset);

    await tester.pumpWidget(
      MaterialApp(
        theme: testTheme(),
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              onPressed: () => showAppSheet<void>(
                context,
                scrollControlled: true,
                heightFactor: 0.5,
                builder: (_) => const Text('hi'),
              ),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();

    expect(find.text('hi'), findsOneWidget);
    // The view is 800 tall and the keyboard covers the bottom 300, so the sheet
    // has to end at 500 instead of hugging the bottom of the screen, and a
    // heightFactor of 0.5 has to be half of what is left (minus the drag
    // handle), not half of 800.
    final sheetContent = find.byType(FractionallySizedBox);
    expect(
      tester.getBottomLeft(sheetContent).dy,
      moreOrLessEquals(500, epsilon: 0.5),
    );
    expect(tester.getSize(sheetContent).height, lessThan(250));
    expect(tester.getBottomLeft(find.text('hi')).dy, lessThanOrEqualTo(500));
  });

  testWidgets('tapping dead space in a sheet dismisses the keyboard', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: testTheme(),
        // The app installs the tap-to-dismiss layer once, at the root; the
        // sheet does not add one of its own.
        builder: (context, child) => AppTapToDismiss(child: child),
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              onPressed: () => showAppSheet<void>(
                context,
                builder: (_) => const Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Padding(
                      padding: EdgeInsets.all(AppSpace.lg),
                      child: TextField(),
                    ),
                    SizedBox(
                      key: Key('dead'),
                      width: double.infinity,
                      height: 100,
                    ),
                  ],
                ),
              ),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();

    await tester.tap(find.byType(TextField));
    await tester.pumpAndSettle();
    expect(
      tester.widget<EditableText>(find.byType(EditableText)).focusNode.hasFocus,
      isTrue,
    );

    await tester.tapAt(tester.getCenter(find.byKey(const Key('dead'))));
    await tester.pumpAndSettle();
    expect(
      tester.widget<EditableText>(find.byType(EditableText)).focusNode.hasFocus,
      isFalse,
    );
  });

  testWidgets(
    'showAppOptionSheet pops tapped value; disabled rows ignore taps',
    (tester) async {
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
                      AppSheetOption(
                        value: 'a',
                        title: 'Alpha',
                        selected: true,
                      ),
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
    },
  );
}
