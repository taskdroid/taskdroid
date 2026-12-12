import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/models/task_context.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/context_editor_sheet.dart';

Future<void> showContextSwitcherSheet(
  BuildContext context,
  TaskState taskState,
) {
  return showAppSheet<void>(
    context,
    builder: (ctx) {
      return StatefulBuilder(
        builder: (context, setModalState) {
          final theme = Theme.of(context);
          final contexts = taskState.contexts;
          final activeId = taskState.activeContext?.id;

          void select(String? id) {
            Navigator.pop(context);
            taskState.setActiveContext(id);
          }

          Future<void> define() async {
            if (await _showDefineDialog(context, taskState)) {
              setModalState(() {});
            }
          }

          return Padding(
            padding: const EdgeInsets.only(
              top: AppSpace.md,
              bottom: AppSpace.lg,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                AppSheetHeader(
                  title: 'Context',
                  trailing: IconButton(
                    icon: const Icon(Icons.add),
                    tooltip: 'Define context',
                    onPressed: define,
                  ),
                ),
                const SizedBox(height: AppSpace.sm),
                if (contexts.isEmpty)
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: AppSpace.lg,
                      vertical: AppSpace.xl,
                    ),
                    child: Center(
                      child: Column(
                        children: [
                          Icon(
                            Icons.filter_alt_outlined,
                            size: 48,
                            color: theme.colorScheme.onSurfaceVariant,
                          ),
                          const SizedBox(height: 8),
                          Text(
                            'No contexts defined',
                            style: theme.textTheme.bodyMedium?.copyWith(
                              color: theme.colorScheme.onSurfaceVariant,
                            ),
                          ),
                          const SizedBox(height: 16),
                          TextButton.icon(
                            onPressed: define,
                            icon: const Icon(Icons.add),
                            label: const Text('Define one'),
                          ),
                        ],
                      ),
                    ),
                  )
                else ...[
                  Flexible(
                    child: SingleChildScrollView(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          for (final taskContext in contexts)
                            _ContextRadioTile(
                              title: taskContext.name,
                              subtitle: _queriesOf(taskContext),
                              isActive: taskContext.id == activeId,
                              onTap: () => select(taskContext.id),
                              onClear: () => select(null),
                              onLongPress: () => _showContextOptions(
                                context,
                                taskState,
                                taskContext,
                                setModalState,
                              ),
                            ),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(height: AppSpace.sm),
                  _ContextRadioTile(
                    title: 'None (clear context)',
                    isActive: activeId == null,
                    onTap: () => select(null),
                  ),
                ],
              ],
            ),
          );
        },
      );
    },
  );
}

/// The context's read and write queries, one per line, or `null` if neither
/// is set.
String? _queriesOf(TaskContext taskContext) {
  final lines = [
    if (taskContext.searchQuery.isNotEmpty) 'read: ${taskContext.searchQuery}',
    if (taskContext.writeQuery.isNotEmpty) 'write: ${taskContext.writeQuery}',
  ];
  return lines.isEmpty ? null : lines.join('\n');
}

Future<bool> _showDefineDialog(
  BuildContext context,
  TaskState taskState,
) async {
  final result = await showAppSheet<Map<String, String>>(
    context,
    scrollControlled: true,
    builder: (_) => const ContextEditorSheet(),
  );
  if (result == null || !context.mounted) return false;
  taskState.defineContext(
    result['name']!,
    result['query'] ?? '',
    writeQuery: result['write'] ?? '',
  );
  return true;
}

Future<void> _showContextOptions(
  BuildContext sheetContext,
  TaskState taskState,
  TaskContext taskContext,
  StateSetter setModalState,
) async {
  final theme = Theme.of(sheetContext);
  final action = await showAppSheet<_ContextAction>(
    sheetContext,
    builder: (context) {
      return Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          AppSheetHeader(title: taskContext.name),
          ListTile(
            leading: Icon(
              Icons.edit_outlined,
              color: theme.colorScheme.primary,
            ),
            title: const Text(
              'Edit',
              style: TextStyle(fontWeight: FontWeight.w500),
            ),
            onTap: () => Navigator.pop(context, _ContextAction.edit),
          ),
          ListTile(
            leading: Icon(Icons.delete_outline, color: theme.colorScheme.error),
            title: Text(
              'Delete',
              style: TextStyle(
                fontWeight: FontWeight.w500,
                color: theme.colorScheme.error,
              ),
            ),
            onTap: () => Navigator.pop(context, _ContextAction.delete),
          ),
          const SizedBox(height: AppSpace.lg),
        ],
      );
    },
  );

  if (action == null || !sheetContext.mounted) return;
  switch (action) {
    case _ContextAction.edit:
      final result = await showAppSheet<Map<String, String>>(
        sheetContext,
        scrollControlled: true,
        builder: (_) => ContextEditorSheet(
          initialName: taskContext.name,
          initialQuery: taskContext.searchQuery,
          initialWrite: taskContext.writeQuery,
        ),
      );
      if (result != null && sheetContext.mounted) {
        taskState.updateContext(
          taskContext.id,
          result['name'] ?? taskContext.name,
          result['query'] ?? taskContext.searchQuery,
          writeQuery: result['write'] ?? taskContext.writeQuery,
        );
        setModalState(() {});
      }
    case _ContextAction.delete:
      await taskState.deleteContext(taskContext.id);
      if (sheetContext.mounted) {
        Navigator.of(sheetContext).pop();
      }
  }
}

enum _ContextAction { edit, delete }

/// A radio row in the switcher: a context, or "None". The active row is
/// highlighted and, when [onClear] is set, offers a Clear button.
class _ContextRadioTile extends StatelessWidget {
  const _ContextRadioTile({
    required this.title,
    this.subtitle,
    required this.isActive,
    required this.onTap,
    this.onClear,
    this.onLongPress,
  });

  final String title;
  final String? subtitle;
  final bool isActive;
  final VoidCallback onTap;
  final VoidCallback? onClear;
  final VoidCallback? onLongPress;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return ListTile(
      leading: Icon(
        isActive ? Icons.radio_button_checked : Icons.radio_button_unchecked,
        color: isActive
            ? theme.colorScheme.primary
            : theme.colorScheme.onSurfaceVariant,
      ),
      title: Text(
        title,
        style: TextStyle(
          fontWeight: isActive ? FontWeight.bold : FontWeight.normal,
          color: isActive ? theme.colorScheme.primary : null,
        ),
      ),
      subtitle: subtitle == null
          ? null
          : Text(
              subtitle!,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
      trailing: isActive && onClear != null
          ? TextButton(onPressed: onClear, child: const Text('Clear'))
          : null,
      onTap: onTap,
      onLongPress: onLongPress,
    );
  }
}
