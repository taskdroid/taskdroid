import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/services/task_queue_service.dart' show TaskQueueView;
import 'package:taskdroid/services/write_query_parser.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/views/onboarding.dart';
import 'package:taskdroid/widgets/app_drawer.dart';
import 'package:taskdroid/widgets/common/empty_view.dart';
import 'package:taskdroid/widgets/common/slow_load_dimmer.dart';
import 'package:taskdroid/widgets/context_switcher_sheet.dart';
import 'package:taskdroid/widgets/filter_picker_sheet.dart';
import 'package:taskdroid/widgets/filter_tabs.dart';
import 'package:taskdroid/widgets/queue_view_row.dart';
import 'package:taskdroid/widgets/task_editor.dart';
import 'package:taskdroid/widgets/task_list.dart';
import 'package:taskdroid/widgets/task_search_row.dart';

class HomePage extends StatefulWidget {
  const HomePage({super.key});

  @override
  State<HomePage> createState() => _HomePageState();
}

class _HomePageState extends State<HomePage>
    with SingleTickerProviderStateMixin {
  String? _lastProfileId;
  bool _hasAttemptedSyncOnStart = false;
  bool _hasInitializedProfile = false;
  bool _isSearchVisible = false;

  late final AnimationController _syncAnimController;

  @override
  void initState() {
    super.initState();
    _syncAnimController = AnimationController(
      duration: const Duration(seconds: 1),
      vsync: this,
    );
  }

  String _emptyStateSubtitle(TaskQueueView queueView) {
    switch (queueView) {
      case TaskQueueView.ready:
        return 'Add your next task to get started.';
      case TaskQueueView.waiting:
        return 'Tasks with future wait dates will appear here.';
      case TaskQueueView.scheduled:
        return 'Tasks scheduled for the future will appear here.';
    }
  }

  String _emptyStateButtonText(TaskQueueView queueView) {
    switch (queueView) {
      case TaskQueueView.ready:
        return 'Add task';
      case TaskQueueView.waiting:
        return 'Switch to Ready';
      case TaskQueueView.scheduled:
        return 'Switch to Ready';
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!_hasInitializedProfile) {
      _hasInitializedProfile = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        _doInitialProfileLoad();
      });
    }
  }

  void _doInitialProfileLoad() {
    final profileState = context.read<ProfileState>();
    final taskState = context.read<TaskState>();
    final appState = context.read<AppState>();

    if (profileState.currentProfile != null) {
      taskState.loadProfile(profileState.currentProfile!);
      _lastProfileId = profileState.currentProfileId;
      _hasAttemptedSyncOnStart = false;
      _handleSyncOnStart(context, appState, profileState, taskState);
    }
  }

  @override
  void dispose() {
    _syncAnimController.dispose();
    super.dispose();
  }

  void _handleSyncOnStart(
    BuildContext context,
    AppState appState,
    ProfileState profileState,
    TaskState taskState,
  ) {
    if (_hasAttemptedSyncOnStart) return;
    if (!appState.syncOnStart) return;

    final profile = profileState.currentProfile;
    if (profile == null || profile.serverUrl.isEmpty) return;
    if (taskState.currentProfileId != profile.id) return;

    _hasAttemptedSyncOnStart = true;

    taskState.sync(profile).then((error) {
      if (!context.mounted) return;
      final theme = Theme.of(context);
      if (error != null) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              'Auto-sync failed: $error',
              style: TextStyle(color: theme.colorScheme.onError),
            ),
            backgroundColor: theme.colorScheme.error,
          ),
        );
      } else {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              'Auto-synced successfully',
              style: TextStyle(color: theme.colorScheme.onPrimaryContainer),
            ),
            backgroundColor: theme.colorScheme.primaryContainer,
            duration: const Duration(seconds: 2),
          ),
        );
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final taskState = context.watch<TaskState>();
    final profileState = context.watch<ProfileState>();
    final appState = context.watch<AppState>();

    if (profileState.currentProfileId != _lastProfileId) {
      _lastProfileId = profileState.currentProfileId;
      _hasAttemptedSyncOnStart = false;
      if (profileState.currentProfile != null) {
        final profile = profileState.currentProfile!;

        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) {
            taskState.loadProfile(profile);
            _handleSyncOnStart(context, appState, profileState, taskState);
          }
        });
      }
    }

    // anim control for sync icon
    if (taskState.isSyncing) {
      if (!_syncAnimController.isAnimating) _syncAnimController.repeat();
    } else {
      if (_syncAnimController.isAnimating) _syncAnimController.reset();
    }

    // check for onboarding
    if (profileState.isLoaded && profileState.profiles.isEmpty) {
      return Scaffold(
        backgroundColor: Theme.of(context).colorScheme.surface,
        body: SafeArea(child: OnboardingPage(onComplete: () {})),
      );
    }

    // standard app layout
    return Scaffold(
      drawer: const AppDrawer(currentRoute: '/'),
      appBar: taskState.isSelectionMode
          ? _buildSelectionBar(context, taskState)
          : _buildTopBar(context, taskState),
      floatingActionButton: taskState.isSelectionMode
          ? null
          : FloatingActionButton.extended(
              elevation: 2,
              onPressed: () => _showCreateSheet(context),
              icon: const Icon(Icons.add),
              label: const Text('New Task'),
            ),
      body: _buildMainBody(context, profileState, taskState),
    );
  }

  Widget _buildMainBody(
    BuildContext context,
    ProfileState profileState,
    TaskState taskState,
  ) {
    if (profileState.currentProfile == null) {
      return const _NoProfileState();
    }

    final usesExplicitStatusScope = taskState.usesExplicitStatusScope;

    return Column(
      children: [
        if (taskState.isSyncing) const LinearProgressIndicator(minHeight: 2),
        const FilterTabsRow(),
        if (usesExplicitStatusScope)
          BroadResultsBar(
            resultCount: taskState.filteredTasks.length,
            isSearchVisible: _isSearchVisible,
            hasActiveFilters:
                taskState.searchQuery.trim().isNotEmpty ||
                taskState.includeTags.isNotEmpty ||
                taskState.excludeTags.isNotEmpty ||
                taskState.includeProjects.isNotEmpty ||
                taskState.excludeProjects.isNotEmpty,
            onToggleSearch: () {
              setState(() {
                _isSearchVisible = !_isSearchVisible;
              });
            },
          )
        else
          QueueViewRow(
            selected: taskState.queueView,
            readyCount: taskState.pendingTasks.length,
            waitingCount: taskState.waitingTasks.length,
            scheduledCount: taskState.scheduledTasks.length,
            onSelected: taskState.setQueueView,
            isSearchVisible: _isSearchVisible,
            onToggleSearch: () {
              setState(() {
                _isSearchVisible = !_isSearchVisible;
              });
            },
            hasActiveFilters:
                taskState.searchQuery.trim().isNotEmpty ||
                taskState.includeTags.isNotEmpty ||
                taskState.excludeTags.isNotEmpty ||
                taskState.includeProjects.isNotEmpty ||
                taskState.excludeProjects.isNotEmpty,
          ),
        SizedBox(
          height: 2,
          child: taskState.isLoading
              ? LinearProgressIndicator(
                  color: Theme.of(context).colorScheme.primary,
                  backgroundColor: Theme.of(context)
                      .colorScheme
                      .surfaceContainerHighest,
                )
              : null,
        ),
        AnimatedSize(
          duration: AppMotion.of(context, AppMotion.normal),
          curve: AppMotion.standard,
          alignment: Alignment.topCenter,
          child: _isSearchVisible
              ? TaskSearchAndFiltersRow(
                  searchQuery: taskState.searchQuery,
                  parsedQuery: taskState.parsedSearchQuery,
                  onSearchChanged: taskState.setSearchQuery,
                  allTags: taskState.allTags,
                  allProjects: taskState.allProjects,
                  includeTags: taskState.includeTags,
                  excludeTags: taskState.excludeTags,
                  tagMatchMode: taskState.tagMatchMode,
                  includeProjects: taskState.includeProjects,
                  excludeProjects: taskState.excludeProjects,
                  projectMatchMode: taskState.projectMatchMode,
                  onOpenTags: () => showTagFilterSheet(context, taskState),
                  onOpenProjects: () =>
                      showProjectFilterSheet(context, taskState),
                  onRemoveTag: taskState.toggleTag,
                  onRemoveExcludedTag: taskState.toggleExcludedTag,
                  onRemoveProject: taskState.toggleProject,
                  onRemoveExcludedProject: taskState.toggleExcludedProject,
                )
              : const SizedBox(width: double.infinity, height: 0),
        ),
        Expanded(
          child: SlowLoadDimmer(
            isLoading: taskState.isLoading,
            child: _buildTaskBody(context, taskState),
          ),
        ),
      ],
    );
  }

  PreferredSizeWidget _buildTopBar(BuildContext context, TaskState taskState) {
    final theme = Theme.of(context);
    final profileState = context.watch<ProfileState>();
    final currentProfile = profileState.currentProfile;
    final initials = (currentProfile?.name.isNotEmpty ?? false)
        ? currentProfile!.name[0].toUpperCase()
        : 'T';
    final activeCtx = taskState.activeContext;

    return AppBar(
      title: InkWell(
        borderRadius: BorderRadius.circular(AppRadius.chip),
        onTap: () => showContextSwitcherSheet(context, taskState),
        child: Padding(
          padding: const EdgeInsets.symmetric(
            horizontal: AppSpace.sm,
            vertical: AppSpace.xs,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Flexible(
                child: Text(
                  activeCtx != null ? activeCtx.name : 'Tasks',
                  style: const TextStyle(fontWeight: FontWeight.w600),
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              Icon(Icons.arrow_drop_down, size: 20),
            ],
          ),
        ),
      ),
      leading: Builder(
        builder: (context) {
          return Padding(
            padding: const EdgeInsets.all(AppSpace.sm),
            child: InkWell(
              borderRadius: BorderRadius.circular(50),
              onTap: () => Scaffold.of(context).openDrawer(),
              child: CircleAvatar(
                radius: 16,
                backgroundColor: theme.colorScheme.primaryContainer,
                foregroundColor: theme.colorScheme.onPrimaryContainer,
                child: Text(
                  initials,
                  style: theme.textTheme.labelLarge?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
            ),
          );
        },
      ),
      actions: [
        if (currentProfile?.serverUrl.isNotEmpty ?? false)
          IconButton(
            onPressed: taskState.isSyncing
                ? null
                : () async {
                    final error = await taskState.sync(currentProfile!);
                    if (!context.mounted) return;
                    final theme = Theme.of(context);
                    final isError = error != null;
                    ScaffoldMessenger.of(context).showSnackBar(
                      SnackBar(
                        content: Text(
                          error ?? 'Sync complete',
                          style: TextStyle(
                            color: isError
                                ? theme.colorScheme.onError
                                : theme.colorScheme.onPrimaryContainer,
                          ),
                        ),
                        backgroundColor: isError
                            ? theme.colorScheme.error
                            : theme.colorScheme.primaryContainer,
                      ),
                    );
                  },
            icon: RotationTransition(
              turns: _syncAnimController,
              child: const Icon(Icons.sync),
            ),
            tooltip: taskState.isSyncing ? 'Syncing...' : 'Sync',
          ),
      ],
    );
  }

  PreferredSizeWidget _buildSelectionBar(
    BuildContext context,
    TaskState taskState,
  ) {
    final count = taskState.selectedTaskUuids.length;
    final theme = Theme.of(context);

    return AppBar(
      backgroundColor: theme.colorScheme.primaryContainer,
      foregroundColor: theme.colorScheme.onPrimaryContainer,
      leading: IconButton(
        icon: const Icon(Icons.close),
        onPressed: taskState.clearSelection,
      ),
      title: Text(
        '$count selected',
        style: const TextStyle(fontWeight: FontWeight.w600),
      ),
      actions: [
        IconButton(
          icon: const Icon(Icons.check_circle_outline),
          tooltip: 'Mark Done',
          onPressed: () async {
            final error = await taskState.bulkMarkDone();
            if (!context.mounted) return;
            _showUndoSnack(
              context,
              error ?? '$count tasks completed',
              isError: error != null,
              onUndo: error == null ? taskState.undo : null,
            );
          },
        ),
        IconButton(
          icon: const Icon(Icons.delete_outline),
          tooltip: 'Delete',
          onPressed: () async {
            final error = await taskState.bulkDelete();
            if (!context.mounted) return;
            _showUndoSnack(
              context,
              error ?? '$count tasks deleted',
              isError: error != null,
              onUndo: error == null ? taskState.undo : null,
            );
          },
        ),
        const SizedBox(width: 8),
      ],
    );
  }

  Widget _buildTaskBody(BuildContext context, TaskState taskState) {
    final sourceTasks = taskState.displaySourceTasks;
    final filteredTasks = taskState.filteredTasks;

    if (taskState.error != null && sourceTasks.isEmpty) {
      return EmptyView(
        icon: Icons.error_outline,
        title: 'Unable to load tasks',
        subtitle: taskState.error!,
        buttonText: 'Retry',
        onPressed: taskState.refreshPendingTasks,
      );
    }

    if (taskState.isLoading && taskState.allTasks.isEmpty) {
      return const Center(child: CircularProgressIndicator());
    }

    if (sourceTasks.isEmpty && !taskState.usesExplicitStatusScope) {
      return EmptyView(
        icon: Icons.task_alt,
        title: 'You\'re all caught up!',
        subtitle: _emptyStateSubtitle(taskState.queueView),
        buttonText: _emptyStateButtonText(taskState.queueView),
        onPressed: () {
          if (taskState.queueView == TaskQueueView.ready) {
            _showCreateSheet(context);
          } else {
            taskState.setQueueView(TaskQueueView.ready);
          }
        },
      );
    }

    if (filteredTasks.isEmpty) {
      return EmptyView(
        icon: Icons.search_off,
        title: 'No matches found',
        subtitle: 'Try adjusting your filters or search query.',
        buttonText: 'Clear filters',
        onPressed: () {
          taskState.clearFilters();
        },
      );
    }

    return TaskListView(
      tasks: filteredTasks,
      onRefresh: taskState.refreshPendingTasks,
    );
  }

  Future<void> _showCreateSheet(BuildContext context) async {
    final taskState = context.read<TaskState>();
    if (taskState.currentProfileId == null) return;

    final ctx = taskState.activeContext;
    final wq = ctx != null && ctx.writeQuery.isNotEmpty
        ? parseWriteQuery(ctx.writeQuery)
        : null;
    final initialValues = wq != null
        ? TaskEditorInitialValues(
            project: wq.project,
            priority: wq.priority,
            tags: wq.tags.toList(),
          )
        : null;

    final result = await showTaskEditorSheet(
      context,
      initialValues: initialValues,
    );
    if (!context.mounted || result == null) return;

    final udaMap = {for (final uda in result.udas) uda.key: uda.value};
    final recurrence = result.recurrence ?? '';

    final error = await taskState.createTask(
      CreateTaskParams(
        description: result.description,
        status: TaskStatus.pending,
        project: result.project,
        priority: result.priority,
        tags: result.tags,
        due: result.due?.toUtc().toIso8601String(),
        wait: result.wait?.toUtc().toIso8601String(),
        scheduled: result.scheduled?.toUtc().toIso8601String(),
        until: result.until?.toUtc().toIso8601String(),
        recurrence: recurrence.isEmpty ? null : recurrence,
        udas: udaMap.entries
            .map((entry) => UdaPair(key: entry.key, value: entry.value))
            .toList(),
      ),
    );

    if (!context.mounted) return;
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(error ?? 'Task created')));
  }

  void _showUndoSnack(
    BuildContext context,
    String message, {
    required bool isError,
    Future<String?> Function()? onUndo,
  }) {
    final theme = Theme.of(context);
    ScaffoldMessenger.of(context).hideCurrentSnackBar();
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(message),
        backgroundColor: isError
            ? theme.colorScheme.error
            : theme.colorScheme.primaryContainer,
        behavior: SnackBarBehavior.floating,
        action: onUndo == null
            ? null
            : SnackBarAction(
                label: 'Undo',
                textColor: isError
                    ? theme.colorScheme.onError
                    : theme.colorScheme.onPrimaryContainer,
                onPressed: () => onUndo(),
              ),
      ),
    );
  }
}

class _NoProfileState extends StatelessWidget {
  const _NoProfileState();

  @override
  Widget build(BuildContext context) {
    return EmptyView(
      icon: Icons.account_circle_outlined,
      title: 'No profile selected',
      subtitle: 'Select or create a profile to start managing tasks.',
      buttonText: 'Open Menu',
      onPressed: () => Scaffold.of(context).openDrawer(),
    );
  }
}
