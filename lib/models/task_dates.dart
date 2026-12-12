/// Date formatting and due-date tone for the task list. Pure helpers so tests
/// can pin [now] instead of depending on the wall clock.
library;

/// How a due date reads in the task list.
enum DueTone { none, overdue, today, upcoming }

/// Formats an ISO-8601 date for a task row: `Today`, `Tomorrow`, `17 Nov`, or
/// `17 Nov 2025`, with a ` HH:mm` suffix when the date has a time of day.
String formatTaskDate(String iso, {DateTime? now}) {
  try {
    final date = DateTime.parse(iso).toLocal();
    final current = (now ?? DateTime.now()).toLocal();
    final today = DateTime(current.year, current.month, current.day);
    final target = DateTime(date.year, date.month, date.day);

    final hasTime = date.hour != 0 || date.minute != 0;
    final timeSuffix = hasTime
        ? ' ${date.hour.toString().padLeft(2, '0')}:${date.minute.toString().padLeft(2, '0')}'
        : '';

    if (target == today) return 'Today$timeSuffix';
    if (target == today.add(const Duration(days: 1))) {
      return 'Tomorrow$timeSuffix';
    }

    const monthNames = [
      'Jan',
      'Feb',
      'Mar',
      'Apr',
      'May',
      'Jun',
      'Jul',
      'Aug',
      'Sep',
      'Oct',
      'Nov',
      'Dec',
    ];
    final month = monthNames[date.month - 1];

    if (date.year == current.year) {
      return '${date.day} $month$timeSuffix';
    }

    return '${date.day} $month ${date.year}$timeSuffix';
  } catch (_) {
    return iso;
  }
}

/// Compares only local calendar days, matching the list's `Today`/`Tomorrow`
/// labels rather than the exact timestamp.
DueTone dueToneFor(String? iso, {DateTime? now}) {
  if (iso == null || iso.isEmpty) return DueTone.none;

  final parsed = DateTime.tryParse(iso);
  if (parsed == null) return DueTone.none;

  final date = parsed.toLocal();
  final current = (now ?? DateTime.now()).toLocal();
  final today = DateTime(current.year, current.month, current.day);
  final target = DateTime(date.year, date.month, date.day);

  if (target.isBefore(today)) return DueTone.overdue;
  if (target == today) return DueTone.today;
  return DueTone.upcoming;
}
