/// Builders for [UpdateTaskParams], the generated update payload. Pure so the
/// task detail screen's edits can be tested without a store.
library;

import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/widgets/task_editor.dart';

/// An update that changes nothing except the given overrides. Every other
/// field is its no-op value: `null`, or `[]` for the list fields.
UpdateTaskParams emptyUpdateParams({
  bool? start,
  String? addAnnotation,
  List<String> removeAnnotations = const [],
}) {
  return UpdateTaskParams(
    description: null,
    status: null,
    project: null,
    priority: null,
    due: null,
    wait: null,
    scheduled: null,
    recurrence: null,
    until: null,
    addTags: [],
    removeTags: [],
    addAnnotation: addAnnotation,
    removeAnnotations: removeAnnotations,
    addDepends: [],
    removeDepends: [],
    start: start,
    setUdas: [],
  );
}

/// Diffs [original] against the editor's [newResult]. Unchanged fields stay
/// `null` (or empty); a cleared field is sent as `''`.
UpdateTaskParams updateParamsFromEditor(
  TaskView original,
  TaskEditorResult newResult,
) {
  final oldTags = Set<String>.from(userTags(original.tags));
  final newTags = Set<String>.from(newResult.tags);
  final addTags = newTags.difference(oldTags).toList();
  final removeTags = oldTags.difference(newTags).toList();

  String? resolveDate(String? oldIso, DateTime? newDate) {
    final newIso = newDate?.toUtc().toIso8601String();
    if (oldIso == newIso) return null;
    if (oldIso != null && newDate != null) {
      final parsedOld = DateTime.tryParse(oldIso);
      if (parsedOld != null && parsedOld.toUtc() == newDate.toUtc()) {
        return null;
      }
    }
    if (newDate == null) return "";
    return newIso;
  }

  final oldDeps = Set<String>.from(original.depends);
  final newDeps = Set<String>.from(newResult.dependencies);
  final addDeps = newDeps.difference(oldDeps).toList();
  final removeDeps = oldDeps.difference(newDeps).toList();

  final oldUdaMap = {
    for (var u in original.udas)
      if (u.key != 'recur' && u.key != 'until') u.key: u.value,
  };
  final newUdaMap = {for (var u in newResult.udas) u.key: u.value};

  final udasToSend = <UdaPair>[];

  newUdaMap.forEach((key, val) {
    if (!oldUdaMap.containsKey(key) || oldUdaMap[key] != val) {
      udasToSend.add(UdaPair(key: key, value: val));
    }
  });

  oldUdaMap.forEach((key, val) {
    if (!newUdaMap.containsKey(key)) {
      udasToSend.add(UdaPair(key: key, value: ""));
    }
  });

  final newDesc = newResult.description;
  final newProj = newResult.project ?? '';
  final newPrio = newResult.priority ?? '';
  final newRecurrence = (newResult.recurrence ?? '').trim();

  return UpdateTaskParams(
    description: newDesc != original.description ? newDesc : null,
    status: null,
    project: newProj != (original.project ?? '') ? newProj : null,
    priority: newPrio != (original.priority ?? '') ? newPrio : null,
    due: resolveDate(original.due, newResult.due),
    wait: resolveDate(original.wait, newResult.wait),
    scheduled: resolveDate(original.scheduled, newResult.scheduled),
    until: resolveDate(original.until, newResult.until),
    recurrence: newRecurrence != (original.recurrence ?? '')
        ? newRecurrence
        : null,
    addTags: addTags,
    removeTags: removeTags,
    addDepends: addDeps,
    removeDepends: removeDeps,
    setUdas: udasToSend,
    addAnnotation: null,
    removeAnnotations: [],
    start: null,
  );
}
