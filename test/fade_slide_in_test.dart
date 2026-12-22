import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/widgets/common/fade_slide_in.dart';

Widget _host({required bool disableAnimations, int index = 0}) {
  return MaterialApp(
    home: Builder(
      builder: (context) {
        return MediaQuery(
          data: MediaQuery.of(
            context,
          ).copyWith(disableAnimations: disableAnimations),
          child: Scaffold(
            body: FadeSlideIn(index: index, child: const Text('row')),
          ),
        );
      },
    ),
  );
}

Finder _fadeTransition() {
  return find.descendant(
    of: find.byType(FadeSlideIn),
    matching: find.byType(FadeTransition),
  );
}

void main() {
  testWidgets('reduce motion shows the row immediately', (tester) async {
    await tester.pumpWidget(_host(disableAnimations: true));
    await tester.pump();

    expect(find.text('row'), findsOneWidget);
    expect(_fadeTransition(), findsNothing);
  });

  testWidgets('the first row fades in and settles fully opaque', (
    tester,
  ) async {
    await tester.pumpWidget(_host(disableAnimations: false));
    await tester.pump();

    expect(tester.widget<FadeTransition>(_fadeTransition()).opacity.value, 0);

    await tester.pumpAndSettle();

    expect(tester.widget<FadeTransition>(_fadeTransition()).opacity.value, 1);
  });

  testWidgets('turning reduce motion off after the first build is safe', (
    tester,
  ) async {
    await tester.pumpWidget(_host(disableAnimations: true));
    await tester.pumpWidget(_host(disableAnimations: false));
    await tester.pump();

    expect(tester.takeException(), isNull);
    expect(find.text('row'), findsOneWidget);
  });
}
