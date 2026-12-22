import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/services/sync_error.dart';
import 'package:taskdroid/widgets/sync_result_snackbar.dart';

import 'test_theme.dart';

/// How a sync error reaches Dart: the bridge wraps the Rust error text.
String _raw(String chain) => 'AnyhowException(Sync error: Sync failed: $chain)';

const _url = 'https://sync.example/v1/client/get-child-version/0';

void main() {
  test('known causes get a plain sentence', () {
    final cases = {
      'error sending request for url ($_url): client error (Connect): '
              'invalid peer certificate: UnknownIssuer':
          "Couldn't verify the server's certificate",
      'error sending request for url ($_url): client error (Connect): '
              'dns error: failed to lookup address information: '
              'No address associated with hostname':
          "Couldn't find the server",
      'error sending request for url ($_url): client error (Connect): '
              'tcp connect error: Connection refused (os error 111)':
          'The server refused the connection',
      'error sending request for url ($_url): client error (Connect): '
              'tcp connect error: Network is unreachable (os error 101)':
          "Couldn't reach the server",
      'error sending request for url ($_url): operation timed out':
          'The server took too long',
      'error while unsealing encrypted value: aead::Error':
          "Couldn't decrypt the server's data",
      'HTTP status client error (403 Forbidden) for url ($_url)':
          'The server rejected the request (HTTP 403)',
      'HTTP status server error (502 Bad Gateway) for url ($_url)':
          'The server had a problem (HTTP 502)',
      'Server Error: Response did not have expected content-type':
          "doesn't look like a TaskChampion sync server",
      'Server Error: error sending request for url ($_url)':
          'private CA settings',
    };
    cases.forEach((chain, expected) {
      expect(
        describeSyncError(_raw(chain)).message,
        contains(expected),
        reason: chain,
      );
    });
  });

  test('an invalid client ID is reported as such', () {
    final failure = describeSyncError(
      'AnyhowException(Invalid input: Invalid UUID `abc`: invalid length)',
    );
    expect(failure.message, "The client ID isn't a valid UUID.");
  });

  test('unknown errors fall back to the unwrapped text in the detail', () {
    final failure = describeSyncError(_raw('something new went wrong'));
    expect(failure.message, 'Sync failed. Tap Details for more.');
    expect(failure.detail, 'something new went wrong');
  });

  testWidgets('a failed sync shows the readable message and its details', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: testTheme(),
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              onPressed: () => showSyncResultSnackBar(
                context,
                _raw(
                  'error sending request for url ($_url): client error '
                  '(Connect): tcp connect error: Connection refused '
                  '(os error 111)',
                ),
              ),
              child: const Text('sync'),
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.text('sync'));
    await tester.pumpAndSettle();
    expect(find.textContaining('refused the connection'), findsOneWidget);
    expect(find.textContaining('AnyhowException'), findsNothing);

    await tester.tap(find.text('Details'));
    await tester.pumpAndSettle();
    expect(find.text('Sync error'), findsOneWidget);
    expect(find.textContaining('os error 111'), findsOneWidget);
  });
}
