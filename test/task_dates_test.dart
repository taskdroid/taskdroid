import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/models/task_dates.dart';

void main() {
  final now = DateTime(2026, 11, 17, 10, 30);

  group('formatTaskDate', () {
    test('today and tomorrow use short labels', () {
      expect(formatTaskDate('2026-11-17T00:00:00', now: now), 'Today');
      expect(formatTaskDate('2026-11-18T00:00:00', now: now), 'Tomorrow');
    });

    test('a time of day is appended', () {
      expect(formatTaskDate('2026-11-17T09:05:00', now: now), 'Today 09:05');
    });

    test('the current year is omitted, other years are kept', () {
      expect(formatTaskDate('2026-12-01T00:00:00', now: now), '1 Dec');
      expect(formatTaskDate('2025-03-04T00:00:00', now: now), '4 Mar 2025');
    });

    test('unparseable input is returned as-is', () {
      expect(formatTaskDate('not-a-date', now: now), 'not-a-date');
    });
  });

  group('dueToneFor', () {
    test('missing or empty dates have no tone', () {
      expect(dueToneFor(null, now: now), DueTone.none);
      expect(dueToneFor('', now: now), DueTone.none);
      expect(dueToneFor('nope', now: now), DueTone.none);
    });

    test('compares local calendar days, not timestamps', () {
      expect(dueToneFor('2026-11-16T23:59:00', now: now), DueTone.overdue);
      expect(dueToneFor('2026-11-17T00:01:00', now: now), DueTone.today);
      expect(dueToneFor('2026-11-17T23:59:00', now: now), DueTone.today);
      expect(dueToneFor('2026-11-18T00:00:00', now: now), DueTone.upcoming);
    });
  });

  group('formatTaskDateTime', () {
    test('always shows the year and time', () {
      // Built from a local DateTime so the expectation is timezone-proof.
      final iso = DateTime(2026, 11, 17, 9, 5).toIso8601String();
      expect(formatTaskDateTime(iso), '17 Nov 2026 09:05');
    });

    test('unparseable input is returned as-is', () {
      expect(formatTaskDateTime('garbage'), 'garbage');
    });
  });

  group('formatElapsed', () {
    final now = DateTime.utc(2026, 12, 11, 12, 0);
    String ago(Duration d) => now.subtract(d).toIso8601String();

    test('reads compactly at each scale', () {
      expect(formatElapsed(ago(const Duration(seconds: 30)), now: now), 'now');
      expect(formatElapsed(ago(const Duration(minutes: 12)), now: now), '12m');
      expect(
        formatElapsed(ago(const Duration(hours: 3, minutes: 59)), now: now),
        '3h',
      );
      expect(
        formatElapsed(ago(const Duration(days: 2, hours: 5)), now: now),
        '2d',
      );
    });

    test('falls back to now for bad or future input', () {
      expect(formatElapsed('not a date', now: now), 'now');
      expect(
        formatElapsed(
          now.add(const Duration(hours: 1)).toIso8601String(),
          now: now,
        ),
        'now',
      );
    });
  });
}
