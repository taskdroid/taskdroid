import 'package:taskdroid/src/rust/api.dart';

/// Tags Taskwarrior reports but does not store as user tags.
///
/// Keep this in sync with `is_virtual_tag_name` in
/// `rust/src/core/utils.rs`, which is the single source of truth; the Rust
/// function also lists `INSTANCE`.
const Set<String> taskwarriorVirtualTags = {
  'BLOCKED',
  'UNBLOCKED',
  'BLOCKING',
  'DUE',
  'DUETODAY',
  'TODAY',
  'OVERDUE',
  'WEEK',
  'MONTH',
  'QUARTER',
  'YEAR',
  'ACTIVE',
  'SCHEDULED',
  'PARENT',
  'CHILD',
  'UNTIL',
  'WAITING',
  'ANNOTATED',
  'READY',
  'YESTERDAY',
  'TOMORROW',
  'TAGGED',
  'PENDING',
  'COMPLETED',
  'DELETED',
  'UDA',
  'ORPHAN',
  'PRIORITY',
  'PROJECT',
  'LATEST',
  'INSTANCE',
};

bool isVirtualTagName(String tag) => taskwarriorVirtualTags.contains(tag);

/// Strips virtual tags, leaving the tags the user actually assigned.
List<String> userTags(Iterable<String> tags) =>
    tags.where((tag) => !isVirtualTagName(tag)).toList();

extension TaskVirtualFlags on TaskView {
  bool get hasProject => project != null && project!.trim().isNotEmpty;

  DateTime? _parseUtc(String? value) {
    if (value == null || value.isEmpty) return null;
    return DateTime.tryParse(value)?.toUtc();
  }

  DateTime? get waitDateUtc {
    return _parseUtc(wait);
  }

  bool isWaitingAt(DateTime nowUtc) {
    final waitDate = waitDateUtc;
    if (waitDate != null && waitDate.isAfter(nowUtc)) {
      return true;
    }
    return isWaiting;
  }

  bool isScheduledForFuture(DateTime nowUtc) {
    final scheduledDate = _parseUtc(scheduled);
    if (scheduledDate == null) return false;
    return scheduledDate.isAfter(nowUtc);
  }
}
