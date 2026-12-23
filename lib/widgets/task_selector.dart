import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/models/task_virtual_flags.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

class TaskSelector extends StatefulWidget {
  final List<String> excludedUuids;

  const TaskSelector({super.key, required this.excludedUuids});

  @override
  State<TaskSelector> createState() => _TaskSelectorState();
}

class _TaskSelectorState extends State<TaskSelector> {
  String _query = '';
  late final Future<List<TaskView>> _candidates;

  @override
  void initState() {
    super.initState();
    _candidates = context.read<TaskState>().loadOpenTasks();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        // Header (the drag handle comes from the theme)
        const AppSheetHeader(title: 'Select Dependency'),
        Expanded(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextField(
                  autofocus: true,
                  onChanged: (val) =>
                      setState(() => _query = val.toLowerCase()),
                  decoration: InputDecoration(
                    hintText: 'Search by description or project...',
                    prefixIcon: const Icon(Icons.search_rounded),
                    filled: true,
                    fillColor: colorScheme.surfaceContainerHighest.withValues(
                      alpha: 0.5,
                    ),
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(AppRadius.input),
                      borderSide: BorderSide.none,
                    ),
                  ),
                ),
                const SizedBox(height: AppSpace.xl),
                Expanded(
                  child: FutureBuilder<List<TaskView>>(
                    future: _candidates,
                    builder: (context, snapshot) {
                      if (snapshot.hasError) {
                        return const Center(
                          child: Text('Could not load your tasks'),
                        );
                      }
                      final candidates = snapshot.data;
                      if (candidates == null) {
                        return const Center(child: CircularProgressIndicator());
                      }
                      final tasks = candidates.where((t) {
                        // filter out already selected or self-referencing tasks
                        if (widget.excludedUuids.contains(t.uuid)) return false;

                        // filter by query
                        if (_query.isEmpty) return true;
                        final matchDesc = t.description.toLowerCase().contains(
                          _query,
                        );
                        final matchProj =
                            t.project?.toLowerCase().contains(_query) ?? false;
                        return matchDesc || matchProj;
                      }).toList();

                      if (tasks.isEmpty) {
                        return Center(
                          child: Column(
                            mainAxisAlignment: MainAxisAlignment.center,
                            children: [
                              Icon(
                                Icons.search_off_rounded,
                                size: 48,
                                color: colorScheme.outline,
                              ),
                              const SizedBox(height: AppSpace.md),
                              Text(
                                'No matching tasks found',
                                style: TextStyle(
                                  color: colorScheme.onSurfaceVariant,
                                ),
                              ),
                            ],
                          ),
                        );
                      }

                      return ListView.separated(
                        keyboardDismissBehavior:
                            ScrollViewKeyboardDismissBehavior.onDrag,
                        physics: const BouncingScrollPhysics(),
                        itemCount: tasks.length,
                        separatorBuilder: (_, _) =>
                            const SizedBox(height: AppSpace.sm),
                        itemBuilder: (context, index) {
                          final task = tasks[index];
                          return _buildTaskItem(
                            context,
                            theme,
                            colorScheme,
                            task,
                          );
                        },
                      );
                    },
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildTaskItem(
    BuildContext context,
    ThemeData theme,
    ColorScheme colorScheme,
    TaskView task,
  ) {

    return InkWell(
      onTap: () => Navigator.pop(context, task.uuid),
      borderRadius: BorderRadius.circular(AppRadius.control),
      // Ink paints the fill on the sheet's Material so the ripple shows above
      // it.
      child: Ink(
        padding: const EdgeInsets.all(AppSpace.md),
        decoration: BoxDecoration(
          color: colorScheme.surfaceContainerHigh,
          borderRadius: BorderRadius.circular(AppRadius.control),
        ),
        child: Row(
          children: [
            DecoratedBox(
              decoration: BoxDecoration(
                color: colorScheme.secondaryContainer,
                shape: BoxShape.circle,
              ),
              child: Padding(
                padding: const EdgeInsets.all(AppSpace.sm),
                child: Icon(
                  Icons.link_rounded,
                  size: 18,
                  color: colorScheme.onSecondaryContainer,
                ),
              ),
            ),
            const SizedBox(width: AppSpace.md),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    task.description,
                    style: theme.textTheme.bodyLarge?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  if (task.hasProject) ...[
                    const SizedBox(height: AppSpace.xs),
                    Text(
                      task.project!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ],
              ),
            ),
            const SizedBox(width: AppSpace.sm),
            Icon(
              Icons.chevron_right_rounded,
              color: colorScheme.onSurfaceVariant,
            ),
          ],
        ),
      ),
    );
  }
}
