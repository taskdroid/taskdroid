import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/widgets/sync_result_snackbar.dart';
import 'package:taskdroid/widgets/task_action_snackbar.dart';

void main() {
  Future<void> show(
    WidgetTester tester,
    void Function(BuildContext context) onPressed,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              onPressed: () => onPressed(context),
              child: const Text('Show'),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('Show'));
    await tester.pumpAndSettle();
  }

  testWidgets('the Undo snackbar goes away by itself', (tester) async {
    await show(
      tester,
      (context) => showTaskActionSnackBar(
        context,
        error: null,
        success: 'Task completed',
        onUndo: () async => null,
      ),
    );
    expect(find.text('Undo'), findsOneWidget);

    await tester.pump(const Duration(seconds: 5));
    await tester.pumpAndSettle();
    expect(find.text('Undo'), findsNothing);
  });

  testWidgets('the sync error snackbar goes away by itself', (tester) async {
    await show(
      tester,
      (context) => showSyncResultSnackBar(context, 'connection refused'),
    );
    expect(find.text('Details'), findsOneWidget);

    await tester.pump(const Duration(seconds: 9));
    await tester.pumpAndSettle();
    expect(find.text('Details'), findsNothing);
  });
}
