import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter/rendering.dart';
import 'package:taskdroid/services/task_queue_service.dart' show TaskQueueView;
import 'package:taskdroid/widgets/queue_view_row.dart';

import 'test_theme.dart';

Widget _host({
  required TaskQueueView selected,
  required ValueChanged<TaskQueueView> onSelected,
  int readyCount = 2,
  int waitingCount = 3,
  int scheduledCount = 4,
}) {
  return MaterialApp(
    theme: testTheme(),
    home: Scaffold(
      body: QueueViewRow(
        selected: selected,
        readyCount: readyCount,
        waitingCount: waitingCount,
        scheduledCount: scheduledCount,
        onSelected: onSelected,
        isSearchVisible: false,
        onToggleSearch: () {},
        hasActiveFilters: false,
      ),
    ),
  );
}

void main() {
  testWidgets('tapping Waiting selects the waiting queue', (tester) async {
    TaskQueueView? selected;
    await tester.pumpWidget(
      _host(
        selected: TaskQueueView.ready,
        onSelected: (view) => selected = view,
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Waiting'));
    await tester.pump();

    expect(selected, TaskQueueView.waiting);
  });

  testWidgets('counts stay whole on a narrow phone', (tester) async {
    // A 360 dp phone with large counts: the old equal-thirds layout cut the
    // counts off. The label may shorten; the count may not.
    tester.view.physicalSize = const Size(360, 640);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);

    await tester.pumpWidget(
      _host(
        selected: TaskQueueView.ready,
        onSelected: (_) {},
        readyCount: 128,
        waitingCount: 12,
        scheduledCount: 345,
      ),
    );
    await tester.pumpAndSettle();

    for (final view in TaskQueueView.values) {
      final count = find.byKey(ValueKey('queue-count-${view.name}'));
      expect(
        tester.renderObject<RenderParagraph>(count).didExceedMaxLines,
        isFalse,
        reason: '${view.name} count truncated',
      );
      expect(tester.takeException(), isNull);
    }
  });
}
