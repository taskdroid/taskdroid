import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/models/task_context.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/context_editor_sheet.dart';

Future<void> showContextSwitcherSheet(
  BuildContext context,
  TaskState taskState,
) async {
  final theme = Theme.of(context);

  final result = await showAppSheet<_ContextSheetResult>(
    context,
    builder: (ctx) {
      return StatefulBuilder(
        builder: (context, setModalState) {
          final contexts = taskState.contexts;
          final activeId = taskState.activeContext?.id;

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
                    onPressed: () async {
                      if (await _showDefineDialog(context, taskState)) {
                        setModalState(() {});
                      }
                    },
                  ),
                ),
                const Padding(
                  padding: EdgeInsets.symmetric(horizontal: AppSpace.lg),
                  child: Divider(),
                ),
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
                            onPressed: () async {
                              if (await _showDefineDialog(
                                context,
                                taskState,
                              )) {
                                setModalState(() {});
                              }
                            },
                            icon: const Icon(Icons.add),
                            label: const Text('Define one'),
                          ),
                        ],
                      ),
                    ),
                  )
                else
                  Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Flexible(
                        child: SingleChildScrollView(
                          child: Column(
                            mainAxisSize: MainAxisSize.min,
                            children: contexts
                                .map(
                                  (ctx) => _ContextListTile(
                                    taskContext: ctx,
                                    isActive: ctx.id == activeId,
                                    theme: theme,
                                    taskState: taskState,
                                    sheetContext: context,
                                    setModalState: setModalState,
                                  ),
                                )
                                .toList(),
                          ),
                        ),
                      ),
                      const Padding(
                        padding: EdgeInsets.symmetric(horizontal: AppSpace.lg),
                        child: Divider(),
                      ),
                      ListTile(
                        contentPadding: const EdgeInsets.symmetric(
                          horizontal: AppSpace.lg,
                        ),
                        leading: Icon(
                          activeId == null
                              ? Icons.radio_button_checked
                              : Icons.radio_button_unchecked,
                          color: activeId == null
                              ? theme.colorScheme.primary
                              : theme.colorScheme.onSurfaceVariant,
                        ),
                        title: Text(
                          'None (clear context)',
                          style: TextStyle(
                            fontWeight: activeId == null
                                ? FontWeight.bold
                                : FontWeight.normal,
                            color: activeId == null
                                ? theme.colorScheme.primary
                                : null,
                          ),
                        ),
                        onTap: () => Navigator.pop(
                          context,
                          const _ContextSheetResult.clear(),
                        ),
                      ),
                    ],
                  ),
              ],
            ),
          );
        },
      );
    },
  );

  if (result == null || !context.mounted) return;

  switch (result) {
    case _SelectContextResult(:final id):
      taskState.setActiveContext(id);
    case _ClearContextResult():
      taskState.clearActiveContext();
  }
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

class _ContextListTile extends StatelessWidget {
  const _ContextListTile({
    required this.taskContext,
    required this.isActive,
    required this.theme,
    required this.taskState,
    required this.sheetContext,
    required this.setModalState,
  });

  final TaskContext taskContext;
  final bool isActive;
  final ThemeData theme;
  final TaskState taskState;
  final BuildContext sheetContext;
  final void Function(void Function()) setModalState;

  @override
  Widget build(BuildContext context) {
    return ListTile(
      contentPadding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
      leading: Icon(
        isActive ? Icons.radio_button_checked : Icons.radio_button_unchecked,
        color: isActive
            ? theme.colorScheme.primary
            : theme.colorScheme.onSurfaceVariant,
      ),
      title: Text(
        taskContext.name,
        style: TextStyle(
          fontWeight: isActive ? FontWeight.bold : FontWeight.normal,
          color: isActive ? theme.colorScheme.primary : null,
        ),
      ),
      subtitle:
          taskContext.searchQuery.isNotEmpty ||
              taskContext.writeQuery.isNotEmpty
          ? Text(
              '${taskContext.searchQuery.isNotEmpty ? 'read: ${taskContext.searchQuery}' : ''}${taskContext.searchQuery.isNotEmpty && taskContext.writeQuery.isNotEmpty ? '\n' : ''}${taskContext.writeQuery.isNotEmpty ? 'write: ${taskContext.writeQuery}' : ''}',
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            )
          : null,
      trailing: isActive
          ? TextButton(
              onPressed: () => Navigator.pop(
                sheetContext,
                const _ContextSheetResult.clear(),
              ),
              child: const Text('Clear'),
            )
          : null,
      onTap: () => Navigator.pop(
        sheetContext,
        _ContextSheetResult.select(taskContext.id),
      ),
      onLongPress: () {
        _showContextOptions();
      },
    );
  }

  Future<void> _showContextOptions() async {
    final action = await showAppSheet<_ContextAction>(
      sheetContext,
      builder: (context) {
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            AppSheetHeader(title: taskContext.name),
            ListTile(
              contentPadding: const EdgeInsets.symmetric(
                horizontal: AppSpace.lg,
              ),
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
              contentPadding: const EdgeInsets.symmetric(
                horizontal: AppSpace.lg,
              ),
              leading: Icon(
                Icons.delete_outline,
                color: theme.colorScheme.error,
              ),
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
        await _showEditDialog(sheetContext);
      case _ContextAction.delete:
        await taskState.deleteContext(taskContext.id);
        if (sheetContext.mounted) {
          Navigator.of(sheetContext).pop();
        }
    }
  }

  Future<void> _showEditDialog(BuildContext parentContext) async {
    final result = await showAppSheet<Map<String, String>>(
      parentContext,
      scrollControlled: true,
      builder: (_) => ContextEditorSheet(
        initialName: taskContext.name,
        initialQuery: taskContext.searchQuery,
        initialWrite: taskContext.writeQuery,
      ),
    );
    if (result != null && parentContext.mounted) {
      taskState.updateContext(
        taskContext.id,
        result['name'] ?? taskContext.name,
        result['query'] ?? taskContext.searchQuery,
        writeQuery: result['write'] ?? taskContext.writeQuery,
      );
      setModalState(() {});
    }
  }
}

enum _ContextAction { edit, delete }

sealed class _ContextSheetResult {
  const _ContextSheetResult();

  const factory _ContextSheetResult.select(String id) = _SelectContextResult;

  const factory _ContextSheetResult.clear() = _ClearContextResult;
}

class _SelectContextResult extends _ContextSheetResult {
  const _SelectContextResult(this.id);

  final String id;
}

class _ClearContextResult extends _ContextSheetResult {
  const _ClearContextResult();
}
