import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/widgets/server_test_result.dart';

import 'test_theme.dart';

Widget _host(Widget child) {
  return MaterialApp(
    theme: testTheme(),
    home: Scaffold(body: child),
  );
}

final _hint = find.textContaining('Using a private CA?');

void main() {
  test('isCertificateError matches certificate and UnknownIssuer only', () {
    expect(isCertificateError('invalid peer certificate'), isTrue);
    expect(isCertificateError('error: UnknownIssuer'), isTrue);
    expect(isCertificateError('timeout'), isFalse);
  });

  testWidgets('success shows the check icon and no hint', (tester) async {
    await tester.pumpWidget(
      _host(const ServerTestResult(message: 'Connected', success: true)),
    );

    expect(find.byIcon(Icons.check_circle_outline), findsOneWidget);
    expect(find.text('Connected'), findsOneWidget);
    expect(_hint, findsNothing);
  });

  testWidgets('a certificate failure shows the hint', (tester) async {
    await tester.pumpWidget(
      _host(
        const ServerTestResult(
          message: 'invalid peer certificate: UnknownIssuer',
          success: false,
        ),
      ),
    );

    expect(find.byIcon(Icons.error_outline), findsOneWidget);
    expect(_hint, findsOneWidget);
  });

  testWidgets('a timeout failure shows no hint', (tester) async {
    await tester.pumpWidget(
      _host(const ServerTestResult(message: 'timeout', success: false)),
    );

    expect(find.byIcon(Icons.error_outline), findsOneWidget);
    expect(_hint, findsNothing);
  });
}
