import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/models/task_dates.dart';
import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/theme/status_colors.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/views/task_detail.dart';
import 'package:taskdroid/widgets/common/app_pressable.dart';
import 'package:taskdroid/widgets/common/fade_slide_in.dart';
import 'package:taskdroid/widgets/common/priority_dot.dart';
import 'package:taskdroid/widgets/task_action_snackbar.dart';

class TaskListView extends StatefulWidget {
  const TaskListView({
    super.key,
    required this.tasks,
    required this.onRefresh,
    this.hasMore = false,
    this.onLoadMore,
  });

  final List<TaskView> tasks;
  final Future<void> Function() onRefresh;

  /// Whether [onLoadMore] can add tasks to the end of [tasks].
  final bool hasMore;

  /// Called when a row near the end is built. May be called again before the
  /// new tasks arrive.
  final VoidCallback? onLoadMore;

  @override
  State<TaskListView> createState() => _TaskListViewState();
}

class _TaskListViewState extends State<TaskListView> {
  /// Rows that have already played their entrance. The list disposes rows
  /// scrolled out of its cache, so without this, scrolling back to the top
  /// rebuilds the first rows and replays their fade.
  final _shown = <String>{};

  /// How close to the end a built row has to be to load more: a few screens,
  /// so the next page is usually there before the user is.
  static const _loadMoreDistance = 30;

  bool _loadMoreScheduled = false;

  /// Asks for more tasks once this frame is built.
  void _scheduleLoadMore() {
    if (_loadMoreScheduled) return;
    _loadMoreScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _loadMoreScheduled = false;
      if (mounted && widget.hasMore) widget.onLoadMore?.call();
    });
  }

  /// Row index by uuid, for [SliverChildBuilderDelegate.findChildIndexCallback].
  late Map<String, int> _indexOf = _indexTasks();

  Map<String, int> _indexTasks() => {
    for (final (i, task) in widget.tasks.indexed) task.uuid: i,
  };

  @override
  void didUpdateWidget(TaskListView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.tasks, widget.tasks)) _indexOf = _indexTasks();
  }

  @override
  Widget build(BuildContext context) {
    final tasks = widget.tasks;
    return RefreshIndicator(
      onRefresh: widget.onRefresh,
      child: CustomScrollView(
        physics: const AlwaysScrollableScrollPhysics(),
        slivers: [
          SliverPadding(
            padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
            sliver: SliverList(
              delegate: SliverChildBuilderDelegate(
                (context, index) {
                  if (widget.hasMore &&
                      index >= tasks.length - _loadMoreDistance) {
                    _scheduleLoadMore();
                  }
                  return Padding(
                    key: ValueKey(tasks[index].uuid),
                    padding: const EdgeInsets.symmetric(
                      vertical: AppSpace.sm / 2,
                    ),
                    child: FadeSlideIn(
                      index: index,
                      animate: _shown.add(tasks[index].uuid),
                      child: TaskListItem(task: tasks[index]),
                    ),
                  );
                },
                childCount: tasks.length,
                // Keeps a row's state when rows above it are removed, so
                // the rows below do not replay their entrance.
                findChildIndexCallback: (key) =>
                    _indexOf[(key as ValueKey<String>).value],
              ),
            ),
          ),
          if (widget.hasMore)
            const SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.only(top: AppSpace.lg),
                child: Center(child: CircularProgressIndicator()),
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

    final meta = _buildMetadata(task, theme);
    final isActive = task.isActive && !isSelectionMode;

    // An active task's card carries a light primary wash so it stands out
    // in the list without another solid accent.
    final cardColor = isSelected
        ? colorScheme.primaryContainer
        : isActive
        ? Color.alphaBlend(
            colorScheme.primary.withValues(alpha: 0.12),
            colorScheme.surfaceContainerLow,
          )
        : colorScheme.surfaceContainerLow;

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
          minHeight: meta == null ? AppRow.single : AppRow.twoLine,
        ),
        padding: const EdgeInsets.symmetric(
          horizontal: AppSpace.lg,
          vertical: AppSpace.sm + AppSpace.xs / 2,
        ),
        decoration: BoxDecoration(
          color: cardColor,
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
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Expanded(
                        child: Text(
                          task.description,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: theme.textTheme.bodyLarge?.copyWith(
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ),
                      const SizedBox(width: AppSpace.sm),
                      _UrgencyPill(urgency: task.urgency),
                    ],
                  ),
                  if (meta != null) ...[
                    const SizedBox(height: AppSpace.xs),
                    // Two lines, so tags at the end of a long meta line
                    // wrap instead of being cut off.
                    Text.rich(
                      meta,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.labelMedium?.copyWith(
                        color: colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ],
              ),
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
          showTaskActionSnackBar(
            context,
            error: error,
            success: 'Task deleted',
            onUndo: taskState.undo,
          );
          if (error == null) {
            await taskState.refreshPendingTasks();
            unawaited(taskState.refreshAutocompleteData());
          }
          return error == null;
        }

        if (task.isRecurringTemplate) {
          showTaskActionSnackBar(context, error: recurringTemplateDoneMessage);
          return false;
        }

        final error = await taskState.markTaskDone(task.uuid);
        if (!context.mounted) return error == null;
        showTaskActionSnackBar(
          context,
          error: error,
          success: 'Task done',
          onUndo: taskState.undo,
        );
        if (error == null) {
          await taskState.refreshPendingTasks();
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

    // Active tasks keep their priority mark; activity is shown by the card
    // wash and the play-icon "12m" lead of the meta line instead.
    return PriorityDot(priority: task.priority);
  }

  /// Up to two lines, most time-critical first: how long an active task has been
  /// running, the due date, the project, the tags, then recurrence and
  /// blocked state. Tags carry their own colour instead of a `+` prefix.
  /// `null` when there is nothing to show.
  TextSpan? _buildMetadata(TaskView task, ThemeData theme) {
    final colorScheme = theme.colorScheme;
    final parts = <InlineSpan>[];

    void add(String text, {Color? color, FontWeight? weight, IconData? icon}) {
      if (parts.isNotEmpty) parts.add(const TextSpan(text: ' · '));
      // An inline Material icon rather than a symbol character: Android
      // draws "▶" as a colour emoji.
      if (icon != null) {
        parts.add(
          WidgetSpan(
            alignment: PlaceholderAlignment.middle,
            child: Icon(icon, size: 16, color: color),
          ),
        );
      }
      parts.add(
        TextSpan(
          text: text,
          style: color == null && weight == null
              ? null
              : TextStyle(color: color, fontWeight: weight),
        ),
      );
    }

    final start = task.start;
    if (task.isActive && start != null && start.isNotEmpty) {
      add(
        formatElapsed(start),
        color: colorScheme.primary,
        weight: FontWeight.w700,
        icon: Icons.play_arrow_rounded,
      );
    }

    final due = task.due;
    if (due != null && due.isNotEmpty) {
      final tone = dueToneFor(due);
      add(
        formatTaskDate(due),
        color: _dueColor(tone, colorScheme),
        weight: tone == DueTone.overdue || tone == DueTone.today
            ? FontWeight.w600
            : null,
      );
    }

    final project = task.project;
    if (project != null && project.isNotEmpty) {
      add(project);
    }

    final tags = userTags(task.tags);
    if (tags.isNotEmpty) {
      add(tags.join(' '), color: colorScheme.tertiary);
    }

    final recurrence = task.recurrence;
    if (recurrence != null && recurrence.isNotEmpty) {
      add(task.isRecurringTemplate ? 'Series $recurrence' : '↻ $recurrence');
    }

    if (task.isBlocked) {
      add('Blocked');
    }

    return parts.isEmpty ? null : TextSpan(children: parts);
  }

  Color _dueColor(DueTone tone, ColorScheme colorScheme) {
    return switch (tone) {
      DueTone.overdue => colorScheme.error,
      DueTone.today => AppStatusColors.warning(colorScheme),
      _ => colorScheme.onSurfaceVariant,
    };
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

/// The task's urgency as a small tinted pill on the title line: red from 20,
/// amber from 10, neutral below. Tinted rather than solid so it never
/// competes with the screen's one accent.
class _UrgencyPill extends StatelessWidget {
  const _UrgencyPill({required this.urgency});

  final double urgency;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final Color foreground;
    final Color background;
    if (urgency >= 20) {
      foreground = colorScheme.error;
      background = colorScheme.error.withValues(alpha: 0.16);
    } else if (urgency >= 10) {
      foreground = AppStatusColors.warning(colorScheme);
      background = foreground.withValues(alpha: 0.16);
    } else {
      foreground = colorScheme.onSurfaceVariant;
      background = colorScheme.surfaceContainerHighest;
    }

    return DecoratedBox(
      key: const ValueKey('urgency-pill'),
      decoration: ShapeDecoration(
        shape: const StadiumBorder(),
        color: background,
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: AppSpace.sm,
          vertical: AppSpace.xs / 2,
        ),
        child: Text(
          urgency.toStringAsFixed(1),
          style: theme.textTheme.labelMedium?.copyWith(
            color: foreground,
            fontWeight: FontWeight.w700,
            fontFeatures: const [FontFeature.tabularFigures()],
          ),
        ),
      ),
    );
  }
}
