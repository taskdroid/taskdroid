import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/widgets/uda_editor.dart';

import 'test_theme.dart';

Widget _host({
  List<UdaPair> initialUdas = const [],
  required void Function(List<UdaPair>) onChanged,
}) {
  return MaterialApp(
    theme: testTheme(),
    home: Scaffold(
      body: SingleChildScrollView(
        child: UdaEditor(initialUdas: initialUdas, onChanged: onChanged),
      ),
    ),
  );
}

/// The key field of the first row.
EditableText _keyField(WidgetTester tester) =>
    tester.widget<EditableText>(find.byType(EditableText).first);

void main() {
  testWidgets('Add Attribute adds a row and focuses its key field', (
    tester,
  ) async {
    await tester.pumpWidget(_host(onChanged: (_) {}));

    await tester.tap(find.text('Add Attribute'));
    await tester.pumpAndSettle();

    expect(find.text('No custom attributes defined'), findsNothing);
    expect(find.text('Key'), findsOneWidget);
    expect(find.text('Value'), findsOneWidget);
    expect(FocusManager.instance.primaryFocus, _keyField(tester).focusNode);
  });

  testWidgets('rows from initialUdas do not take focus', (tester) async {
    await tester.pumpWidget(
      _host(
        initialUdas: [UdaPair(key: 'estimate', value: '3')],
        onChanged: (_) {},
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('estimate'), findsOneWidget);
    expect(_keyField(tester).focusNode.hasFocus, isFalse);
  });

  testWidgets('typing a key and value reports the pair', (tester) async {
    List<UdaPair>? reported;
    await tester.pumpWidget(_host(onChanged: (pairs) => reported = pairs));

    await tester.tap(find.text('Add Attribute'));
    await tester.pumpAndSettle();

    final fields = find.byType(TextField);
    await tester.enterText(fields.at(0), 'estimate');
    await tester.enterText(fields.at(1), '3h');
    await tester.pump();

    expect(reported, isNotNull);
    expect(reported!.length, 1);
    expect(reported!.single.key, 'estimate');
    expect(reported!.single.value, '3h');
  });

  testWidgets('the delete button removes the row', (tester) async {
    List<UdaPair>? reported;
    await tester.pumpWidget(
      _host(
        initialUdas: [UdaPair(key: 'estimate', value: '3')],
        onChanged: (pairs) => reported = pairs,
      ),
    );

    await tester.tap(find.byIcon(Icons.delete_outline));
    await tester.pumpAndSettle();

    expect(find.text('estimate'), findsNothing);
    expect(find.text('No custom attributes defined'), findsOneWidget);
    expect(reported, isEmpty);
  });
}
