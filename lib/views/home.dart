import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/models/task_queue_view.dart' show TaskQueueView;
import 'package:taskdroid/models/home_widget.dart';
import 'package:taskdroid/services/home_widget_service.dart';
import 'package:taskdroid/services/write_query_parser.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/views/onboarding.dart';
import 'package:taskdroid/views/task_detail.dart';
import 'package:taskdroid/widgets/app_drawer.dart';
import 'package:taskdroid/widgets/common/empty_view.dart';
import 'package:taskdroid/widgets/common/slow_load_dimmer.dart';
import 'package:taskdroid/widgets/context_switcher_sheet.dart';
import 'package:taskdroid/widgets/filter_picker_sheet.dart';
import 'package:taskdroid/widgets/filter_tabs.dart';
import 'package:taskdroid/widgets/queue_view_row.dart';
import 'package:taskdroid/widgets/sync_result_snackbar.dart';
import 'package:taskdroid/widgets/task_action_snackbar.dart';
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

  bool _isCreateSheetOpen = false;

  final HomeWidgetService _homeWidgets = HomeWidgetService();
  late final AppLifecycleListener _lifecycleListener;
  late final AnimationController _syncAnimController;

  @override
  void initState() {
    super.initState();
    _homeWidgets.onLaunch(_openFromWidget);
    // Filters such as +TODAY change with the date, so catch up on return.
    _lifecycleListener = AppLifecycleListener(onResume: _refreshHomeWidgets);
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

  Future<void> _doInitialProfileLoad() async {
    if (!mounted) return;
    final profileState = context.read<ProfileState>();
    final taskState = context.read<TaskState>();
    final appState = context.read<AppState>();

    unawaited(_openFromWidget().then((_) => _refreshHomeWidgets()));

    final profile = profileState.currentProfile;
    if (profile != null) {
      _lastProfileId = profileState.currentProfileId;
      _hasAttemptedSyncOnStart = false;
      await taskState.loadProfile(profile);
      if (!mounted) return;
      _handleSyncOnStart(context, appState, profileState, taskState);
    }
  }

  Future<void> _refreshHomeWidgets() async {
    if (!mounted) return;
    final profileState = context.read<ProfileState>();
    final taskState = context.read<TaskState>();
    await profileState.loaded;
    // Load the current profile first, so its open database is reused.
    final profile = profileState.currentProfile;
    if (profile != null) await taskState.loadProfile(profile);
    if (!mounted) return;
    await taskState.refreshHomeWidgets(profileState.profiles);
  }

  /// Handles a tap on a home-screen widget, if one opened the app: switches to
  /// the widget's profile, then opens the task or the new-task sheet.
  Future<void> _openFromWidget() async {
    final launch = await _homeWidgets.takeLaunch();
    if (launch == null || !mounted) return;

    final profileState = context.read<ProfileState>();
    final taskState = context.read<TaskState>();
    await profileState.loaded;
    if (!mounted) return;

    final config = launch.config;
    final profile = profileState.profiles
        .where((p) => p.id == config.profileId)
        .firstOrNull;
    if (profile == null) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text("This widget's profile was deleted")),
      );
      return;
    }

    if (profileState.currentProfileId != profile.id) {
      // An open editor would save its task into the new profile.
      Navigator.of(context).popUntil((route) => route.isFirst);
      await profileState.setCurrentProfile(profile.id);
    }
    await taskState.loadProfile(profile);
    // A later tap may have switched to another widget's profile meanwhile.
    bool isCurrent() => profileState.currentProfileId == profile.id;
    if (!mounted || !isCurrent()) return;

    switch (launch.action) {
      case HomeWidgetAction.add:
        await _showCreateSheet(context, writeQuery: config.writeQuery);
      case HomeWidgetAction.task:
        final uuid = launch.uuid;
        if (uuid == null) return;
        // Asking the database would wait for a running sync.
        if (taskState.findTaskByUuid(uuid) == null) {
          await taskState.getTaskByUuid(uuid);
        }
        if (!mounted || !isCurrent()) return;
        await Navigator.of(context).push(
          MaterialPageRoute<void>(
            builder: (_) => TaskDetailPage(taskUuid: uuid),
          ),
        );
      case HomeWidgetAction.list:
        break;
    }
  }

  @override
  void dispose() {
    _lifecycleListener.dispose();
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
      showSyncResultSnackBar(context, error, automatic: true);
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

        WidgetsBinding.instance.addPostFrameCallback((_) async {
          if (!mounted) return;
          await taskState.loadProfile(profile);
          if (!context.mounted) return;
          _handleSyncOnStart(context, appState, profileState, taskState);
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
              onPressed: () => _createInContext(context, taskState),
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
    final hasActiveFilters =
        taskState.searchQuery.trim().isNotEmpty ||
        taskState.includeTags.isNotEmpty ||
        taskState.excludeTags.isNotEmpty ||
        taskState.includeProjects.isNotEmpty ||
        taskState.excludeProjects.isNotEmpty;
    void toggleSearch() => setState(() => _isSearchVisible = !_isSearchVisible);

    return Column(
      children: [
        if (taskState.isSyncing) const LinearProgressIndicator(minHeight: 2),
        const FilterTabsRow(),
        if (usesExplicitStatusScope)
          BroadResultsBar(
            resultCount: taskState.resultCount,
            isSearchVisible: _isSearchVisible,
            hasActiveFilters: hasActiveFilters,
            onToggleSearch: toggleSearch,
          )
        else
          QueueViewRow(
            selected: taskState.queueView,
            readyCount: taskState.queueCount(TaskQueueView.ready),
            waitingCount: taskState.queueCount(TaskQueueView.waiting),
            scheduledCount: taskState.queueCount(TaskQueueView.scheduled),
            onSelected: taskState.setQueueView,
            isSearchVisible: _isSearchVisible,
            onToggleSearch: toggleSearch,
            hasActiveFilters: hasActiveFilters,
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
                    showSyncResultSnackBar(context, error);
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
            final actionableCount = taskState.selectedTaskUuids
                .where(
                  (uuid) =>
                      taskState.findTaskByUuid(uuid)?.isRecurringTemplate !=
                      true,
                )
                .length;
            if (actionableCount == 0) {
              showTaskActionSnackBar(
                context,
                error: recurringTemplateDoneMessage,
              );
              return;
            }
            final error = await taskState.bulkMarkDone();
            if (!context.mounted) return;
            final noun = actionableCount == 1 ? 'task' : 'tasks';
            showTaskActionSnackBar(
              context,
              error: error,
              success: '$actionableCount $noun completed',
              onUndo: taskState.undo,
            );
          },
        ),
        IconButton(
          icon: const Icon(Icons.delete_outline),
          tooltip: 'Delete',
          onPressed: () async {
            final actionableCount = taskState.selectedTaskUuids
                .where(
                  (uuid) =>
                      taskState.findTaskByUuid(uuid)?.isRecurringTemplate !=
                      true,
                )
                .length;
            if (actionableCount == 0) {
              showTaskActionSnackBar(
                context,
                error:
                    'Recurring series templates must be deleted individually.',
              );
              return;
            }
            final error = await taskState.bulkDelete();
            if (!context.mounted) return;
            final noun = actionableCount == 1 ? 'task' : 'tasks';
            showTaskActionSnackBar(
              context,
              error: error,
              success: '$actionableCount $noun deleted',
              onUndo: taskState.undo,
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
            _createInContext(context, taskState);
          } else {
            taskState.setQueueView(TaskQueueView.ready);
          }
        },
      );
    }

    // Everything loaded so far is filtered out, but more is on its way.
    if (filteredTasks.isEmpty && taskState.hasMoreTasks) {
      return const Center(child: CircularProgressIndicator());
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
      hasMore: taskState.hasMoreTasks,
      onLoadMore: taskState.loadMoreTasks,
    );
  }

  Future<void> _createInContext(BuildContext context, TaskState taskState) =>
      _showCreateSheet(
        context,
        writeQuery: taskState.activeContext?.writeQuery ?? '',
      );

  /// Opens the new-task sheet, filled in from [writeQuery].
  Future<void> _showCreateSheet(
    BuildContext context, {
    required String writeQuery,
  }) async {
    final taskState = context.read<TaskState>();
    // A second tap on a widget keeps the draft that is already open.
    if (taskState.currentProfileId == null || _isCreateSheetOpen) return;

    final wq = writeQuery.isNotEmpty ? parseWriteQuery(writeQuery) : null;
    final initialValues = wq != null
        ? TaskEditorInitialValues(
            project: wq.project,
            priority: wq.priority,
            tags: wq.tags.toList(),
          )
        : null;

    _isCreateSheetOpen = true;
    final result = await showTaskEditorSheet(
      context,
      initialValues: initialValues,
    ).whenComplete(() => _isCreateSheetOpen = false);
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
