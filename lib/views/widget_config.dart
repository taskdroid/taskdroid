import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/models/home_widget.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/models/task_context.dart';
import 'package:taskdroid/services/credentials_storage.dart';
import 'package:taskdroid/services/home_widget_service.dart';
import 'package:taskdroid/services/task_context_service.dart';
import 'package:taskdroid/services/task_filter_service.dart';
import 'package:taskdroid/services/task_tab_service.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_section_card.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/common/app_value_row.dart';
import 'package:taskdroid/widgets/common/empty_view.dart';

/// Shown by Android when a widget is placed or reconfigured: picks the
/// profile, context and, for a task list, the filter tab it is made from.
class WidgetConfigPage extends StatefulWidget {
  const WidgetConfigPage({super.key});

  @override
  State<WidgetConfigPage> createState() => _WidgetConfigPageState();
}

class _WidgetConfigPageState extends State<WidgetConfigPage> {
  static const _channel = MethodChannel('org.taskdroid/home_widget');

  final _contextService = TaskContextService();
  final _tabService = TaskTabService();

  bool _isLoading = true;
  bool _isSaving = false;
  bool _isTaskList = true;
  List<Profile> _profiles = [];

  Profile? _profile;
  TaskContext? _context;

  /// `null` shows every task.
  FilterTab? _tab;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    HomeWidgetConfig? previous;
    try {
      final setup = await _channel.invokeMapMethod<String, dynamic>('getSetup');
      _isTaskList = setup?['isTaskList'] as bool? ?? true;
      if (setup?['config'] case final String json) {
        previous = HomeWidgetConfig.fromJson(
          jsonDecode(json) as Map<String, dynamic>,
        );
      }
    } catch (e) {
      debugPrint('Widget setup error: $e');
    }

    _profiles = await CredentialsStorage.loadProfiles();
    final currentId = await CredentialsStorage.loadCurrentProfileId();
    final profile =
        _profiles.where((p) => p.id == previous?.profileId).firstOrNull ??
        _profiles.where((p) => p.id == currentId).firstOrNull ??
        _profiles.firstOrNull;
    if (profile != null) {
      await _selectProfile(
        profile,
        contextId: previous?.contextId,
        tabId: previous?.tabId,
      );
    }
    if (mounted) setState(() => _isLoading = false);
  }

  Future<void> _selectProfile(
    Profile profile, {
    String? contextId,
    String? tabId,
  }) async {
    await _contextService.loadContexts(profile.id);
    await _tabService.loadTabs(profile.id, TaskFilterService());
    if (!mounted) return;
    setState(() {
      _profile = profile;
      _context = _contextService.contexts
          .where((c) => c.id == contextId)
          .firstOrNull;
      _tab = _filterTabs.where((t) => t.id == tabId).firstOrNull;
    });
  }

  /// Tabs that filter something; the others are the same as "All tasks".
  List<FilterTab> get _filterTabs => _tabService.filterTabs
      .where((tab) => _tabService.tabQuery(tab).isNotEmpty)
      .toList();

  Future<void> _pickProfile() async {
    final id = await showAppOptionSheet<String>(
      context,
      title: 'Profile',
      options: [
        for (final profile in _profiles)
          AppSheetOption(
            value: profile.id,
            title: profile.name,
            selected: profile.id == _profile?.id,
          ),
      ],
    );
    if (id == null || id == _profile?.id) return;
    await _selectProfile(_profiles.firstWhere((p) => p.id == id));
  }

  // The empty id stands for "none": a sheet returns null when dismissed.
  Future<void> _pickContext() async {
    String? queryOf(TaskContext ctx) {
      final query = _isTaskList ? ctx.searchQuery : ctx.writeQuery;
      return query.isEmpty ? null : query;
    }

    final id = await showAppOptionSheet<String>(
      context,
      title: 'Context',
      options: [
        AppSheetOption(value: '', title: 'None', selected: _context == null),
        for (final ctx in _contextService.contexts)
          AppSheetOption(
            value: ctx.id,
            title: ctx.name,
            subtitle: queryOf(ctx),
            selected: ctx.id == _context?.id,
          ),
      ],
    );
    if (id == null || !mounted) return;
    setState(() {
      _context = _contextService.contexts.where((c) => c.id == id).firstOrNull;
    });
  }

  Future<void> _pickTab() async {
    final id = await showAppOptionSheet<String>(
      context,
      title: 'Filter',
      options: [
        AppSheetOption(value: '', title: 'All tasks', selected: _tab == null),
        for (final tab in _filterTabs)
          AppSheetOption(
            value: tab.id,
            title: tab.name,
            subtitle: _tabService.tabQuery(tab),
            selected: tab.id == _tab?.id,
          ),
      ],
    );
    if (id == null || !mounted) return;
    setState(() => _tab = _filterTabs.where((t) => t.id == id).firstOrNull);
  }

  HomeWidgetConfig _buildConfig(Profile profile) {
    final names = [?_context?.name, if (_isTaskList) ?_tab?.name];
    return HomeWidgetConfig(
      isTaskList: _isTaskList,
      profileId: profile.id,
      title: names.isNotEmpty
          ? names.join(' · ')
          : _isTaskList
          ? 'Tasks'
          : 'Add task',
      contextId: _context?.id,
      tabId: _tab?.id,
      query: combineQueries(
        _context?.searchQuery ?? '',
        _tab == null ? '' : _tabService.tabQuery(_tab!),
      ),
      writeQuery: _context?.writeQuery ?? '',
    );
  }

  Future<void> _save(Profile profile) async {
    setState(() => _isSaving = true);
    try {
      final config = _buildConfig(profile);
      await _channel.invokeMethod<void>('finishSetup', {
        'config': jsonEncode(config.toJson()),
        if (_isTaskList)
          'snapshot': await loadWidgetSnapshot(
            await openTaskManager(profile),
            config.query,
          ),
      });
    } catch (e) {
      debugPrint('Widget save error: $e');
      if (!mounted) return;
      setState(() => _isSaving = false);
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text("Couldn't load this profile's tasks")),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final profile = _profile;
    return Scaffold(
      appBar: AppBar(
        leading: const CloseButton(onPressed: SystemNavigator.pop),
        title: Text(
          _isTaskList ? 'Task list widget' : 'Quick add widget',
          style: const TextStyle(fontWeight: FontWeight.w600),
        ),
      ),
      body: SafeArea(
        child: _isLoading
            ? const Center(child: CircularProgressIndicator())
            : profile == null
            ? const EmptyView(
                icon: Icons.account_circle_outlined,
                title: 'No profiles yet',
                subtitle: 'Open Taskdroid and create a profile first.',
              )
            : _buildForm(context, profile),
      ),
    );
  }

  Widget _buildForm(BuildContext context, Profile profile) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.all(AppSpace.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Expanded(
            child: ListView(
              children: [
                AppSectionCard.rows([
                  AppValueRow(
                    icon: Icons.account_circle_outlined,
                    label: 'Profile',
                    value: profile.name,
                    onTap: _pickProfile,
                  ),
                  AppValueRow(
                    icon: Icons.layers_outlined,
                    label: 'Context',
                    value: _context?.name,
                    placeholder: 'None',
                    onTap: _pickContext,
                  ),
                  if (_isTaskList)
                    AppValueRow(
                      icon: Icons.filter_list,
                      label: 'Filter',
                      value: _tab?.name ?? 'All tasks',
                      onTap: _pickTab,
                    ),
                ]),
                const SizedBox(height: AppSpace.md),
                Text(
                  _isTaskList
                      ? 'Filters come from your tabs. The widget keeps these '
                            'choices, whatever is active in the app.'
                      : 'New tasks start with the context\'s write filter.',
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: theme.colorScheme.onSurfaceVariant,
                  ),
                ),
              ],
            ),
          ),
          FilledButton(
            onPressed: _isSaving ? null : () => _save(profile),
            child: const Text('Save widget'),
          ),
        ],
      ),
    );
  }
}
