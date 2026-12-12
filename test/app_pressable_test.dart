import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/widgets/common/app_pressable.dart';

Widget _host({required Widget child, bool disableAnimations = false}) {
  return MaterialApp(
    home: Builder(
      builder: (context) {
        return MediaQuery(
          data: MediaQuery.of(
            context,
          ).copyWith(disableAnimations: disableAnimations),
          child: Scaffold(body: Center(child: child)),
        );
      },
    ),
  );
}

void main() {
  testWidgets('a tap calls onTap', (tester) async {
    var taps = 0;
    await tester.pumpWidget(
      _host(
        child: AppPressable(
          haptic: false,
          onTap: () => taps++,
          child: const SizedBox(width: 80, height: 48),
        ),
      ),
    );

    await tester.pumpAndSettle();
    await tester.tap(find.byType(AppPressable));
    await tester.pump();

    expect(taps, 1);
  });

  testWidgets('a long press calls onLongPress and not onTap', (tester) async {
    var taps = 0;
    var longPresses = 0;
    await tester.pumpWidget(
      _host(
        child: AppPressable(
          haptic: false,
          onTap: () => taps++,
          onLongPress: () => longPresses++,
          child: const SizedBox(width: 80, height: 48),
        ),
      ),
    );

    await tester.pumpAndSettle();
    await tester.longPress(find.byType(AppPressable));
    await tester.pump();

    expect(longPresses, 1);
    expect(taps, 0);
  });

  testWidgets('reduce motion leaves the press scale at 1.0', (tester) async {
    await tester.pumpWidget(
      _host(
        disableAnimations: true,
        child: AppPressable(
          haptic: false,
          onTap: () {},
          child: const SizedBox(width: 80, height: 48),
        ),
      ),
    );

    await tester.pumpAndSettle();
    final gesture = await tester.startGesture(
      tester.getCenter(find.byType(AppPressable)),
    );
    await tester.pump();

    final transform = tester.widget<Transform>(
      find.descendant(
        of: find.byType(AppPressable),
        matching: find.byType(Transform),
      ),
    );
    expect(transform.transform.getMaxScaleOnAxis(), 1.0);

    await gesture.up();
  });
}
