import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/models/task_dates.dart';
import 'package:taskdroid/models/task_update.dart';
import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/services/calendar_service.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_collapsible_section.dart';
import 'package:taskdroid/widgets/common/app_section_card.dart';
import 'package:taskdroid/widgets/common/app_section_header.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/common/app_value_row.dart';
import 'package:taskdroid/widgets/common/empty_view.dart';
import 'package:taskdroid/widgets/common/priority_dot.dart';
import 'package:taskdroid/widgets/task_editor.dart';

enum SeriesScope { single, entire }

/// Route entry point: resolves the task and the calendar flag, then shows
/// [TaskDetailView] or a not-found state.
class TaskDetailPage extends StatelessWidget {
  final String taskUuid;

  const TaskDetailPage({super.key, required this.taskUuid});

  @override
  Widget build(BuildContext context) {
    return Consumer<TaskState>(
      builder: (context, taskState, _) {
        final task = taskState.findTaskByUuid(taskUuid);
        if (task == null) {
          return Scaffold(
            appBar: AppBar(),
            body: EmptyView(
              icon: Icons.error_outline,
              title: 'Task not found',
              subtitle: 'This task may have been deleted, completed, or removed during sync.',
              buttonText: 'Go Back',
              onPressed: () => Navigator.of(context).pop(),
            ),
          );
        }

        final profileState = context.watch<ProfileState>();
        return TaskDetailView(
          task: task,
          isCalendarSyncEnabled:
              profileState.currentProfile?.calendarSync ?? false,
        );
      },
    );
  }
}

/// The task detail screen for a resolved [task]. Needs a [TaskState] above it
/// for its actions, but not a [ProfileState].
class TaskDetailView extends StatelessWidget {
  final TaskView task;
  final bool isCalendarSyncEnabled;

  const TaskDetailView({
    super.key,
    required this.task,
    required this.isCalendarSyncEnabled,
  });

  @override
  Widget build(BuildContext context) {
    String duration = '60';
    try {
      final u = task.udas.firstWhere((x) => x.key == 'duration');
      if (u.value.isNotEmpty) duration = u.value;
    } catch (_) {}

    return Scaffold(
      appBar: AppBar(
        title: const Text(
          'Task Details',
          style: TextStyle(fontWeight: FontWeight.w600),
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.edit_outlined),
            tooltip: 'Edit Task',
            onPressed: () => _showEditDialog(context),
          ),
          const SizedBox(width: AppSpace.sm),
        ],
      ),
      body: ListView(
        padding: EdgeInsets.fromLTRB(
          AppSpace.lg,
          AppSpace.sm,
          AppSpace.lg,
          AppSpace.xl + MediaQuery.paddingOf(context).bottom,
        ),
        children: [
          _DetailHeader(task: task),
          const SizedBox(height: AppSpace.lg),
          _DetailActions(task: task),
          const SizedBox(height: AppSpace.xl),
          _CalendarSyncStatus(
            task: task,
            isCalendarSyncEnabled: isCalendarSyncEnabled,
            duration: duration,
          ),
          _DatesSection(task: task),
          const SizedBox(height: AppSpace.xl),
          if (_PropertiesSection.hasContent(task)) ...[
            _PropertiesSection(task: task),
            const SizedBox(height: AppSpace.xl),
          ],
          if (task.udas.isNotEmpty) ...[
            _UdaSection(task: task),
            const SizedBox(height: AppSpace.xl),
          ],
          _NotesSection(task: task),
        ],
      ),
    );
  }

  Future<void> _showEditDialog(BuildContext context) async {
    final taskState = Provider.of<TaskState>(context, listen: false);
    var editTarget = task;
    var mode = TaskEditorMode.normal;
    var updateSeries = false;

    if (task.isRecurringTemplate) {
      mode = TaskEditorMode.series;
      updateSeries = true;
    } else if (task.isRecurringInstance) {
      final scope = await _chooseRecurringEditScope(context);
      if (scope == null || !context.mounted) return;
      updateSeries = scope == SeriesScope.entire;
      mode = updateSeries ? TaskEditorMode.series : TaskEditorMode.instance;

      if (updateSeries) {
        final parentUuid = task.parentUuid;
        if (parentUuid == null) return;
        final parent = await taskState.getTaskByUuid(parentUuid);
        if (!context.mounted) return;
        if (parent == null) {
          ScaffoldMessenger.of(context).showSnackBar(
            const SnackBar(
              content: Text('Recurring series template not found'),
            ),
          );
          return;
        }
        editTarget = parent;
      }
    }

    final result = await showTaskEditorSheet(
      context,
      originalTask: editTarget,
      mode: mode,
    );

    if (result != null && context.mounted) {
      final updateParams = updateParamsFromEditor(editTarget, result);
      final error = updateSeries
          ? await taskState.updateTaskSeries(task.uuid, updateParams)
          : await taskState.updateTask(editTarget.uuid, updateParams);
      if (error != null && context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(error)));
      }
    }
  }

  Future<SeriesScope?> _chooseRecurringEditScope(BuildContext context) {
    return showAppSheet<SeriesScope>(
      context,
      builder: (ctx) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const AppSheetHeader(title: 'Edit recurring task'),
          ListTile(
            contentPadding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
            leading: const Icon(Icons.event_available_outlined),
            title: const Text('This instance only'),
            subtitle: const Text('Change just this occurrence'),
            onTap: () => Navigator.pop(ctx, SeriesScope.single),
          ),
          ListTile(
            contentPadding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
            leading: const Icon(Icons.all_inclusive),
            title: const Text('Entire series'),
            subtitle: const Text('Update the template and pending instances'),
            onTap: () => Navigator.pop(ctx, SeriesScope.entire),
          ),
          const SizedBox(height: AppSpace.lg),
        ],
      ),
    );
  }
}

/// Status chips, description and project. No container: the Start button is
/// the screen's one solid accent.
class _DetailHeader extends StatelessWidget {
  final TaskView task;

  const _DetailHeader({required this.task});

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    final chips = <Widget>[
      if (task.isActive)
        _StatusChip(
          label: 'Active',
          icon: Icons.play_arrow_rounded,
          background: colorScheme.tertiaryContainer,
          foreground: colorScheme.onTertiaryContainer,
        ),
      if (task.isBlocked)
        _StatusChip(
          label: 'Blocked',
          background: colorScheme.errorContainer,
          foreground: colorScheme.onErrorContainer,
        ),
      if (task.isWaiting)
        _StatusChip(
          label: 'Waiting',
          background: colorScheme.secondaryContainer,
          foreground: colorScheme.onSecondaryContainer,
        ),
      if (task.isRecurringTemplate)
        _StatusChip(
          label: 'Series',
          background: colorScheme.surfaceContainerHighest,
          foreground: colorScheme.onSurfaceVariant,
        )
      else if (task.isRecurringInstance)
        _StatusChip(
          label: task.recurrenceIndex == null
              ? 'Instance'
              : 'Instance #${task.recurrenceIndex! + BigInt.one}',
          background: colorScheme.surfaceContainerHighest,
          foreground: colorScheme.onSurfaceVariant,
        ),
    ];

    final project = task.project;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (chips.isNotEmpty) ...[
          Wrap(spacing: AppSpace.xs, runSpacing: AppSpace.xs, children: chips),
          const SizedBox(height: AppSpace.sm),
        ],
        Text(
          task.description,
          style: theme.textTheme.headlineSmall?.copyWith(
            fontWeight: FontWeight.w600,
          ),
        ),
        if (project != null) ...[
          const SizedBox(height: AppSpace.sm),
          Row(
            children: [
              Icon(
                Icons.folder_outlined,
                size: 18,
                color: colorScheme.onSurfaceVariant,
              ),
              const SizedBox(width: AppSpace.xs),
              Flexible(
                child: Text(
                  project,
                  style: theme.textTheme.bodyMedium?.copyWith(
                    fontWeight: FontWeight.w600,
                    color: colorScheme.onSurfaceVariant,
                  ),
                ),
              ),
            ],
          ),
        ],
      ],
    );
  }
}

class _StatusChip extends StatelessWidget {
  const _StatusChip({
    required this.label,
    required this.background,
    required this.foreground,
    this.icon,
  });

  final String label;
  final IconData? icon;
  final Color background;
  final Color foreground;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(AppRadius.chip),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: AppSpace.sm,
          vertical: AppSpace.xs,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (icon != null) ...[
              Icon(icon, size: 16, color: foreground),
              const SizedBox(width: AppSpace.xs),
            ],
            Text(
              label,
              style: Theme.of(context).textTheme.labelSmall
                  ?.copyWith(fontWeight: FontWeight.w600, color: foreground),
            ),
          ],
        ),
      ),
    );
  }
}

class _DetailActions extends StatelessWidget {
  final TaskView task;

  const _DetailActions({required this.task});

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    final isStarted = task.isActive;
    const minSize = Size(0, AppRow.single);
    const shape = StadiumBorder();

    return Row(
      children: [
        Expanded(
          flex: 4,
          child: FilledButton.icon(
            onPressed: () {
              HapticFeedback.lightImpact();
              _toggleStart(context);
            },
            style: FilledButton.styleFrom(minimumSize: minSize, shape: shape),
            icon: Icon(
              isStarted ? Icons.pause_rounded : Icons.play_arrow_rounded,
            ),
            label: Text(isStarted ? 'Pause Task' : 'Start Task'),
          ),
        ),
        const SizedBox(width: AppSpace.sm),
        Expanded(
          flex: 3,
          child: FilledButton.tonalIcon(
            onPressed: () {
              HapticFeedback.lightImpact();
              _markDone(context);
            },
            style: FilledButton.styleFrom(minimumSize: minSize, shape: shape),
            icon: const Icon(Icons.check),
            label: const Text('Done'),
          ),
        ),
        const SizedBox(width: AppSpace.sm),
        IconButton.filledTonal(
          onPressed: () {
            HapticFeedback.lightImpact();
            _deleteTask(context);
          },
          style: IconButton.styleFrom(
            backgroundColor: colorScheme.errorContainer,
            foregroundColor: colorScheme.onErrorContainer,
            minimumSize: const Size.square(AppRow.single),
            shape: shape,
          ),
          icon: const Icon(Icons.delete_outline),
          tooltip: 'Delete',
        ),
      ],
    );
  }

  Future<void> _toggleStart(BuildContext context) async {
    final taskState = context.read<TaskState>();

    final error = await taskState.updateTask(
      task.uuid,
      emptyUpdateParams(start: !task.isActive),
    );

    if (error != null && context.mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(error)));
    }
  }

  Future<void> _markDone(BuildContext context) async {
    final taskState = context.read<TaskState>();
    if (task.isRecurringTemplate) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text(
            'Recurring series templates cannot be completed. Delete the series or set Repeat Until instead.',
          ),
          behavior: SnackBarBehavior.floating,
        ),
      );
      return;
    }

    final error = await taskState.markTaskDoneSingle(task.uuid);
    if (!context.mounted) return;

    ScaffoldMessenger.of(context).hideCurrentSnackBar();
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(error ?? 'Task completed'),
        behavior: SnackBarBehavior.floating,
        action: error == null
            ? SnackBarAction(label: 'Undo', onPressed: () => taskState.undo())
            : null,
      ),
    );

    if (error == null) Navigator.of(context).pop();
  }

  Future<void> _deleteTask(BuildContext context) async {
    final taskState = context.read<TaskState>();

    if (task.isRecurringTemplate || task.isRecurringInstance) {
      final scope = await showAppSheet<SeriesScope>(
        context,
        builder: (ctx) {
          final error = Theme.of(ctx).colorScheme.error;
          return Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const AppSheetHeader(title: 'Delete recurring task'),
              ListTile(
                contentPadding: const EdgeInsets.symmetric(
                  horizontal: AppSpace.lg,
                ),
                leading: const Icon(Icons.delete_outline),
                title: const Text('This task only'),
                subtitle: const Text('Delete only this single task'),
                onTap: () => Navigator.pop(ctx, SeriesScope.single),
              ),
              ListTile(
                contentPadding: const EdgeInsets.symmetric(
                  horizontal: AppSpace.lg,
                ),
                leading: Icon(Icons.delete_sweep, color: error),
                title: Text('Entire series', style: TextStyle(color: error)),
                subtitle: const Text('Delete this task and all its instances'),
                onTap: () => Navigator.pop(ctx, SeriesScope.entire),
              ),
              const SizedBox(height: AppSpace.lg),
            ],
          );
        },
      );

      if (scope == null) return;
      if (scope == SeriesScope.entire) {
        final error = await taskState.deleteTaskSeries(task.uuid);
        if (!context.mounted) return;
        ScaffoldMessenger.of(context).hideCurrentSnackBar();
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(error ?? 'Series deleted'),
            behavior: SnackBarBehavior.floating,
            action: error == null
                ? SnackBarAction(
                    label: 'Undo',
                    onPressed: () => taskState.undo(),
                  )
                : null,
          ),
        );
        if (error == null && context.mounted) Navigator.of(context).pop();
        return;
      }
    }

    final error = await taskState.deleteTaskSingle(task.uuid);
    if (!context.mounted) return;
    ScaffoldMessenger.of(context).hideCurrentSnackBar();
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(error ?? 'Task deleted'),
        behavior: SnackBarBehavior.floating,
        action: error == null
            ? SnackBarAction(label: 'Undo', onPressed: () => taskState.undo())
            : null,
      ),
    );
    if (error == null && context.mounted) Navigator.of(context).pop();
  }
}

class _DatesSection extends StatelessWidget {
  final TaskView task;

  const _DatesSection({required this.task});

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;

    AppValueRow row(IconData icon, String label, String iso, {Color? tone}) {
      return AppValueRow(
        icon: icon,
        label: label,
        value: formatTaskDateTime(iso),
        valueColor: tone,
      );
    }

    final due = task.due;
    final dueTone = switch (dueToneFor(due)) {
      DueTone.overdue => colorScheme.error,
      DueTone.today => colorScheme.primary,
      _ => null,
    };

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const AppSectionHeader('Dates', bottomPadding: AppSpace.titleToCard),
        AppSectionCard.rows([
          if (due != null) row(Icons.event, 'Due', due, tone: dueTone),
          if (task.wait != null) row(Icons.hourglass_empty, 'Wait', task.wait!),
          if (task.scheduled != null)
            row(Icons.schedule, 'Scheduled', task.scheduled!),
          if (task.until != null) row(Icons.event_busy, 'Until', task.until!),
          if (task.start != null) row(Icons.play_arrow, 'Started', task.start!),
          row(Icons.add_circle_outline, 'Created', task.entry),
          row(Icons.edit_note, 'Modified', task.modified),
        ]),
      ],
    );
  }
}

class _PropertiesSection extends StatelessWidget {
  final TaskView task;

  const _PropertiesSection({required this.task});

  static bool hasContent(TaskView task) =>
      task.priority != null ||
      userTags(task.tags).isNotEmpty ||
      task.recurrence != null ||
      task.depends.isNotEmpty;

  static const _priorityNames = {'H': 'High', 'M': 'Medium', 'L': 'Low'};

  @override
  Widget build(BuildContext context) {
    final tags = userTags(task.tags);
    final taskState = context.read<TaskState>();
    final priority = task.priority;
    final recurrence = task.recurrence;

    final rows = <Widget>[
      if (priority != null)
        AppValueRow(
          leading: SizedBox.square(
            dimension: 20,
            child: Center(child: PriorityDot(priority: priority)),
          ),
          label: 'Priority',
          value: _priorityNames[priority] ?? priority,
        ),
      if (tags.isNotEmpty) _TagsRow(tags: tags),
      if (recurrence != null)
        AppValueRow(
          icon: Icons.loop,
          label: 'Recurrence',
          value: '${_recurrenceKind()} - $recurrence',
        ),
      for (final uuid in task.depends)
        AppValueRow(
          icon: Icons.link,
          label: 'Blocked by',
          value: taskState.getTaskDescription(uuid),
          onTap: () => Navigator.push(
            context,
            MaterialPageRoute(builder: (_) => TaskDetailPage(taskUuid: uuid)),
          ),
        ),
    ];

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const AppSectionHeader('Details', bottomPadding: AppSpace.titleToCard),
        AppSectionCard.rows(rows),
      ],
    );
  }

  String _recurrenceKind() {
    final instanceNumber = task.recurrenceIndex == null
        ? ''
        : '#${task.recurrenceIndex! + BigInt.one}';
    return task.isRecurringTemplate
        ? 'Series template'
        : task.isRecurringInstance
        ? 'Instance $instanceNumber'
        : 'Repeating task';
  }
}

/// A label row whose tag chips wrap, so it cannot be an [AppValueRow].
class _TagsRow extends StatelessWidget {
  const _TagsRow({required this.tags});

  final List<String> tags;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: AppRow.single),
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: AppSpace.lg,
          vertical: AppSpace.md,
        ),
        child: Row(
          children: [
            Icon(
              Icons.label_outline,
              size: 20,
              color: colorScheme.onSurfaceVariant,
            ),
            const SizedBox(width: AppSpace.md),
            Text('Tags', style: theme.textTheme.bodyLarge),
            const SizedBox(width: AppSpace.md),
            Expanded(
              child: Wrap(
                spacing: AppSpace.xs,
                runSpacing: AppSpace.xs,
                alignment: WrapAlignment.end,
                children: [
                  for (final tag in tags)
                    DecoratedBox(
                      decoration: BoxDecoration(
                        color: colorScheme.secondaryContainer,
                        borderRadius: BorderRadius.circular(AppRadius.chip),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: AppSpace.sm,
                          vertical: AppSpace.xs,
                        ),
                        child: Text(
                          '+$tag',
                          style: theme.textTheme.labelMedium?.copyWith(
                            color: colorScheme.onSecondaryContainer,
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _UdaSection extends StatelessWidget {
  final TaskView task;

  const _UdaSection({required this.task});

  @override
  Widget build(BuildContext context) {
    return AppSectionCard(
      padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
      child: AppCollapsibleSection(
        title: 'Custom attributes',
        initiallyExpanded: false,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (final pair in task.udas)
              AppValueRow(
                label: pair.key,
                value: pair.value,
                padding: EdgeInsets.zero,
              ),
          ],
        ),
      ),
    );
  }
}

class _NotesSection extends StatelessWidget {
  final TaskView task;

  const _NotesSection({required this.task});

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    final notes = <Widget>[];
    for (final note in task.annotations) {
      if (notes.isNotEmpty) notes.add(const SizedBox(height: AppSpace.sm));
      notes.add(_buildNote(context, note));
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            const AppSectionHeader('Notes', bottomPadding: 0),
            TextButton.icon(
              onPressed: () => _showAddNoteSheet(context),
              icon: const Icon(Icons.add_comment_outlined, size: 18),
              label: const Text('Add Note'),
            ),
          ],
        ),
        const SizedBox(height: AppSpace.titleToCard),
        if (notes.isEmpty)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: AppSpace.sm),
            child: Text(
              'No notes added yet.',
              style: theme.textTheme.bodyMedium?.copyWith(
                color: colorScheme.onSurfaceVariant,
              ),
            ),
          )
        else
          ...notes,
      ],
    );
  }

  Widget _buildNote(BuildContext context, TaskAnnotation note) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    return DecoratedBox(
      decoration: BoxDecoration(
        color: colorScheme.surfaceContainerLow,
        borderRadius: BorderRadius.circular(AppRadius.card),
      ),
      child: Padding(
        padding: const EdgeInsets.all(AppSpace.lg),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: Text(
                    note.description,
                    style: theme.textTheme.bodyMedium,
                  ),
                ),
                IconButton(
                  onPressed: () {
                    HapticFeedback.mediumImpact();
                    _deleteAnnotation(context, note.entry);
                  },
                  icon: Icon(
                    Icons.close,
                    size: 18,
                    color: colorScheme.onSurfaceVariant,
                  ),
                  tooltip: 'Delete note',
                  visualDensity: VisualDensity.compact,
                ),
              ],
            ),
            const SizedBox(height: AppSpace.xs),
            Text(
              formatTaskDateTime(note.entry),
              style: theme.textTheme.labelSmall?.copyWith(
                color: colorScheme.onSurfaceVariant,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Future<void> _deleteAnnotation(BuildContext context, String entryDate) async {
    final taskState = context.read<TaskState>();

    final error = await taskState.updateTask(
      task.uuid,
      emptyUpdateParams(removeAnnotations: [entryDate]),
    );

    if (error != null && context.mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(error)));
    }
  }

  Future<void> _showAddNoteSheet(BuildContext context) async {
    final result = await showAppSheet<String>(
      context,
      scrollControlled: true,
      builder: (_) => const _AddNoteSheet(),
    );

    if (result != null && result.isNotEmpty && context.mounted) {
      final taskState = context.read<TaskState>();
      final error = await Future.delayed(
        Duration.zero,
        () => taskState.updateTask(
          task.uuid,
          emptyUpdateParams(addAnnotation: result),
        ),
      );
      if (error != null && context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(error)));
      }
    }
  }
}

/// Pops with the trimmed note text, or `null` on cancel.
class _AddNoteSheet extends StatefulWidget {
  const _AddNoteSheet();

  @override
  State<_AddNoteSheet> createState() => _AddNoteSheetState();
}

class _AddNoteSheetState extends State<_AddNoteSheet> {
  final _controller = TextEditingController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        ValueListenableBuilder<TextEditingValue>(
          valueListenable: _controller,
          builder: (context, value, _) => AppSheetActionBar(
            title: 'Add Note',
            onCancel: () => Navigator.pop(context),
            actionLabel: 'Save',
            onAction: value.text.trim().isEmpty
                ? null
                : () => Navigator.pop(context, value.text.trim()),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(
            AppSpace.lg,
            AppSpace.md,
            AppSpace.lg,
            AppSpace.xl,
          ),
          // Matches the task editor's description field.
          child: TextField(
            controller: _controller,
            autofocus: true,
            minLines: 3,
            maxLines: 3,
            textCapitalization: TextCapitalization.sentences,
            style: theme.textTheme.titleLarge,
            decoration: const InputDecoration(
              hintText: 'Enter your note...',
              isCollapsed: true,
              filled: false,
              contentPadding: EdgeInsets.zero,
              border: InputBorder.none,
              enabledBorder: InputBorder.none,
              focusedBorder: InputBorder.none,
              disabledBorder: InputBorder.none,
              errorBorder: InputBorder.none,
              focusedErrorBorder: InputBorder.none,
            ),
          ),
        ),
      ],
    );
  }
}

class _CalendarSyncStatus extends StatefulWidget {
  final TaskView task;
  final bool isCalendarSyncEnabled;
  final String duration;

  const _CalendarSyncStatus({
    required this.task,
    required this.isCalendarSyncEnabled,
    required this.duration,
  });

  @override
  State<_CalendarSyncStatus> createState() => _CalendarSyncStatusState();
}

class _CalendarSyncStatusState extends State<_CalendarSyncStatus> {
  bool? _exists;

  bool get _hasEventDate =>
      widget.task.due != null ||
      widget.task.scheduled != null ||
      widget.task.wait != null;

  @override
  void initState() {
    super.initState();
    _check();
  }

  @override
  void didUpdateWidget(covariant _CalendarSyncStatus oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.task.uuid != widget.task.uuid) {
      _exists = null;
      _check();
    }
  }

  Future<void> _check() async {
    if (!widget.isCalendarSyncEnabled || !_hasEventDate) return;
    final uuid = widget.task.uuid;
    try {
      final exists = await CalendarService().eventExists(uuid);
      if (!mounted || widget.task.uuid != uuid) return;
      setState(() => _exists = exists);
    } catch (_) {
      if (!mounted) return;
      setState(() => _exists = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (!widget.isCalendarSyncEnabled || !_hasEventDate) {
      return const SizedBox.shrink();
    }

    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    final checking = _exists == null;
    final synced = _exists == true;

    final Color iconColor;
    final IconData icon;
    final String title;
    final String subtitle;

    if (checking) {
      iconColor = colorScheme.onSurfaceVariant;
      icon = Icons.sync;
      title = 'Checking calendar sync…';
      subtitle = '';
    } else if (synced) {
      iconColor = colorScheme.tertiary;
      icon = Icons.event_available;
      title = 'Synced to calendar';
      subtitle = '· ${widget.duration} min';
    } else {
      iconColor = colorScheme.error;
      icon = Icons.sync_problem;
      title = 'Not synced to calendar';
      subtitle = '· open Settings to fix';
    }

    return Padding(
      padding: const EdgeInsets.only(bottom: AppSpace.xl),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: colorScheme.surfaceContainerLow,
          borderRadius: BorderRadius.circular(AppRadius.control),
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(
            horizontal: AppSpace.md,
            vertical: AppSpace.sm,
          ),
          child: Row(
            children: [
              if (checking)
                SizedBox.square(
                  dimension: 18,
                  child: CircularProgressIndicator(
                    strokeWidth: 2,
                    color: iconColor,
                  ),
                )
              else
                Icon(icon, size: 18, color: iconColor),
              const SizedBox(width: AppSpace.sm),
              Expanded(
                child: Text(
                  title,
                  style: theme.textTheme.labelLarge,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              if (subtitle.isNotEmpty)
                Text(
                  subtitle,
                  style: theme.textTheme.labelMedium?.copyWith(
                    color: colorScheme.onSurfaceVariant,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
