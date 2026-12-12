import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/widgets/common/app_section_card.dart';

import 'test_theme.dart';

void main() {
  testWidgets('row dividers are inset equally from both edges of the card', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: testTheme(),
        home: Scaffold(
          body: AppSectionCard.rows(const [
            SizedBox(height: 40, child: Text('one')),
            SizedBox(height: 40, child: Text('two')),
          ]),
        ),
      ),
    );

    final card = tester.getRect(find.byType(AppSectionCard));
    final line = tester.getRect(find.byType(Divider));
    // The hairline is drawn inside the Divider's box, between its indents.
    final divider = tester.widget<Divider>(find.byType(Divider));
    final left = line.left + divider.indent! - card.left;
    final right = card.right - (line.right - divider.endIndent!);

    expect(left, greaterThan(0));
    expect(right, left);
  });
}
