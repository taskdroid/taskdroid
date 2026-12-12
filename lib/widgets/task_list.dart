import 'dart:async';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/models/task_dates.dart';
import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/views/task_detail.dart';
import 'package:taskdroid/widgets/common/app_pressable.dart';
import 'package:taskdroid/widgets/common/fade_slide_in.dart';

class TaskListView extends StatelessWidget {
  const TaskListView({super.key, required this.tasks, required this.onRefresh});

  final List<TaskView> tasks;
  final Future<void> Function() onRefresh;

  @override
  Widget build(BuildContext context) {
    return RefreshIndicator(
      onRefresh: onRefresh,
      child: CustomScrollView(
        physics: const AlwaysScrollableScrollPhysics(),
        slivers: [
          SliverPadding(
            padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
            sliver: SliverList(
              delegate: SliverChildBuilderDelegate(
                (context, index) => Padding(
                  padding: const EdgeInsets.symmetric(
                    vertical: AppSpace.sm / 2,
                  ),
                  child: FadeSlideIn(
                    key: ValueKey(tasks[index].uuid),
                    index: index,
                    child: TaskListItem(task: tasks[index]),
                  ),
                ),
                childCount: tasks.length,
              ),
            ),
          ),
          const SliverToBoxAdapter(child: SizedBox(height: 120)),
        ],
      ),
    );
  }
}

class TaskListItem extends StatelessWidget {
  const TaskListItem({super.key, required this.task});

  final TaskView task;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final appState = context.watch<AppState>();
    final taskState = context.watch<TaskState>();

    final isSelected = taskState.selectedTaskUuids.contains(task.uuid);
    final isSelectionMode = taskState.isSelectionMode;

    final meta = _buildMetadata(
      task,
      showBuiltinTags: appState.showBuiltinTagsInTaskList,
    );
    final dueLabel = task.due == null ? null : formatTaskDate(task.due!);
    final dueTone = dueToneFor(task.due);

    final tile = AppPressable(
      onTap: () {
        if (isSelectionMode) {
          taskState.toggleTaskSelection(task.uuid);
          return;
        }
        Navigator.push(
          context,
          MaterialPageRoute(
            builder: (context) => TaskDetailPage(taskUuid: task.uuid),
          ),
        );
      },
      onLongPress: () => taskState.toggleTaskSelection(task.uuid),
      child: Container(
        constraints: BoxConstraints(
          minHeight: meta.isEmpty ? AppRow.single : AppRow.twoLine,
        ),
        padding: const EdgeInsets.symmetric(
          horizontal: AppSpace.lg,
          vertical: AppSpace.md,
        ),
        decoration: BoxDecoration(
          color: isSelected
              ? colorScheme.primaryContainer
              : colorScheme.surfaceContainerLow,
          borderRadius: BorderRadius.circular(AppRadius.card),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Fixed slot, centred on the first title line.
            SizedBox(
              width: 20,
              child: Padding(
                padding: const EdgeInsets.only(top: AppSpace.xs),
                child: Align(
                  alignment: Alignment.topCenter,
                  child: _leadingMark(
                    colorScheme: colorScheme,
                    isSelectionMode: isSelectionMode,
                    isSelected: isSelected,
                  ),
                ),
              ),
            ),
            const SizedBox(width: AppSpace.md),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(
                    task.description,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodyLarge?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  if (meta.isNotEmpty) ...[
                    const SizedBox(height: AppSpace.xs),
                    Text(
                      meta,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.labelMedium?.copyWith(
                        color: colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ],
              ),
            ),
            const SizedBox(width: AppSpace.md),
            Column(
              crossAxisAlignment: CrossAxisAlignment.end,
              mainAxisSize: MainAxisSize.min,
              children: [
                if (dueLabel != null)
                  Text(
                    dueLabel,
                    style: theme.textTheme.labelMedium?.copyWith(
                      color: _dueColor(dueTone, colorScheme),
                    ),
                  ),
                if (dueLabel != null) const SizedBox(height: AppSpace.xs),
                Text(
                  task.urgency.toStringAsFixed(1),
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: _urgencyColor(task.urgency, colorScheme),
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );

    if (isSelectionMode) {
      return tile;
    }

    return Dismissible(
      key: Key(task.uuid),
      background: _buildSwipeBackground(
        context,
        appState.leftSwipeAction,
        Alignment.centerLeft,
      ),
      secondaryBackground: _buildSwipeBackground(
        context,
        appState.rightSwipeAction,
        Alignment.centerRight,
      ),
      confirmDismiss: (direction) async {
        final action = direction == DismissDirection.startToEnd
            ? appState.leftSwipeAction
            : appState.rightSwipeAction;

        if (action == SwipeAction.none) return false;

        if (action == SwipeAction.delete) {
          final error = await taskState.deleteTask(task.uuid);
          if (!context.mounted) return error == null;
          _showSnack(
            context,
            error ?? 'Task deleted',
            taskState,
            canUndo: error == null,
          );
          if (error == null) {
            unawaited(taskState.refreshPendingTasks());
            unawaited(taskState.refreshAutocompleteData());
          }
          return error == null;
        }

        if (task.isRecurringTemplate) {
          _showSnack(
            context,
            'Recurring series templates cannot be completed. Delete the series or set Repeat Until instead.',
            taskState,
            canUndo: false,
          );
          return false;
        }

        final error = await taskState.markTaskDone(task.uuid);
        if (!context.mounted) return error == null;
        _showSnack(
          context,
          error ?? 'Task done',
          taskState,
          canUndo: error == null,
        );
        if (error == null) {
          unawaited(taskState.refreshPendingTasks());
          unawaited(taskState.refreshAutocompleteData());
        }
        return error == null;
      },
      child: tile,
    );
  }

  Widget _leadingMark({
    required ColorScheme colorScheme,
    required bool isSelectionMode,
    required bool isSelected,
  }) {
    if (isSelectionMode) {
      return Icon(
        isSelected ? Icons.check_circle : Icons.circle_outlined,
        size: 20,
        color: isSelected ? colorScheme.primary : colorScheme.outline,
      );
    }

    if (task.isActive) {
      return Icon(
        Icons.play_arrow_rounded,
        size: 18,
        color: colorScheme.tertiary,
      );
    }

    final color = switch (task.priority) {
      'H' => colorScheme.error,
      'M' => colorScheme.tertiary,
      'L' => colorScheme.primary.withValues(alpha: 0.6),
      _ => colorScheme.outlineVariant,
    };

    return Container(
      width: 10,
      height: 10,
      decoration: BoxDecoration(shape: BoxShape.circle, color: color),
    );
  }

  String _buildMetadata(TaskView task, {required bool showBuiltinTags}) {
    final parts = <String>[];

    final project = task.project;
    if (project != null && project.isNotEmpty) {
      parts.add(project);
    }

    final tags = visibleTaskTags(task.tags, showStateTags: showBuiltinTags);
    if (tags.isNotEmpty) {
      parts.addAll(tags.take(3).map((tag) => '+$tag'));
      if (tags.length > 3) {
        parts.add('+${tags.length - 3} more');
      }
    }

    final recurrence = task.recurrence;
    if (recurrence != null && recurrence.isNotEmpty) {
      parts.add(
        task.isRecurringTemplate ? 'Series $recurrence' : '↻ $recurrence',
      );
    }

    if (task.isBlocked) {
      parts.add('Blocked');
    }

    return parts.join(' · ');
  }

  Color _dueColor(DueTone tone, ColorScheme colorScheme) {
    return switch (tone) {
      DueTone.overdue => colorScheme.error,
      DueTone.today => colorScheme.primary,
      _ => colorScheme.onSurfaceVariant,
    };
  }

  Color _urgencyColor(double urgency, ColorScheme colorScheme) {
    if (urgency >= 20) return colorScheme.error;
    if (urgency >= 10) return colorScheme.tertiary;
    return colorScheme.onSurfaceVariant;
  }

  void _showSnack(
    BuildContext context,
    String message,
    TaskState taskState, {
    required bool canUndo,
  }) {
    final theme = Theme.of(context);
    ScaffoldMessenger.of(context).hideCurrentSnackBar();
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(message),
        behavior: SnackBarBehavior.floating,
        backgroundColor: theme.colorScheme.inverseSurface,
        action: canUndo
            ? SnackBarAction(
                label: 'Undo',
                textColor: theme.colorScheme.onInverseSurface,
                onPressed: () => taskState.undo(),
              )
            : null,
      ),
    );
  }

  Widget _buildSwipeBackground(
    BuildContext context,
    SwipeAction action,
    Alignment alignment,
  ) {
    if (action == SwipeAction.none) return const SizedBox.shrink();

    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final isDelete = action == SwipeAction.delete;

    final color = isDelete
        ? colorScheme.errorContainer
        : colorScheme.secondaryContainer;
    final iconColor = isDelete
        ? colorScheme.onErrorContainer
        : colorScheme.onSecondaryContainer;
    final icon = isDelete ? Icons.delete_outline : Icons.check;
    final text = isDelete ? 'Delete' : 'Done';

    return Container(
      alignment: alignment,
      padding: const EdgeInsets.symmetric(horizontal: AppSpace.xl),
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(AppRadius.card),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (alignment == Alignment.centerRight)
            Text(
              text,
              style: TextStyle(color: iconColor, fontWeight: FontWeight.bold),
            ),
          if (alignment == Alignment.centerRight)
            const SizedBox(width: AppSpace.sm),
          Icon(icon, color: iconColor),
          if (alignment == Alignment.centerLeft)
            const SizedBox(width: AppSpace.sm),
          if (alignment == Alignment.centerLeft)
            Text(
              text,
              style: TextStyle(color: iconColor, fontWeight: FontWeight.bold),
            ),
        ],
      ),
    );
  }
}
