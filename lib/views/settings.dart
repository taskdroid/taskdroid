import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/services/calendar_service.dart';
import 'package:taskdroid/services/profile_storage.dart';
import 'package:taskdroid/services/storage_locations.dart';
import 'package:taskdroid/services/storage_permissions.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/app_drawer.dart';
import 'package:taskdroid/widgets/common/app_list_row.dart';
import 'package:taskdroid/widgets/common/app_section_card.dart';
import 'package:taskdroid/widgets/common/app_section_header.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/common/app_value_row.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key});

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  String _getActionName(SwipeAction action) {
    switch (action) {
      case SwipeAction.none:
        return 'None';
      case SwipeAction.markDone:
        return 'Mark Done';
      case SwipeAction.delete:
        return 'Delete';
    }
  }

  @override
  Widget build(BuildContext context) {
    final appState = context.watch<AppState>();
    final profileState = context.watch<ProfileState>();
    final currentProfile = profileState.currentProfile;
    final calendarSyncOn = currentProfile?.calendarSync ?? false;
    final recurrenceLimit = context.watch<TaskState>().recurrenceLimit;

    return Scaffold(
      appBar: AppBar(title: const Text('Settings')),
      drawer: const AppDrawer(currentRoute: '/settings'),
      body: ListView(
        padding: const EdgeInsets.fromLTRB(
          AppSpace.lg,
          AppSpace.sm,
          AppSpace.lg,
          AppSpace.xl,
        ),
        children: [
          const AppSectionHeader('Appearance'),
          AppSectionCard.rows([
            AppListRow.toggle(
              title: 'Dark theme',
              subtitle: 'Reduces eye strain in low light',
              value: appState.isDarkTheme,
              onChanged: (value) =>
                  context.read<AppState>().setDarkTheme(value),
            ),
            AppListRow.toggle(
              title: 'Show tag and project filters',
              subtitle: 'Hide the filter chips and use query syntax instead',
              value: appState.showTagProjectFilters,
              onChanged: (value) =>
                  context.read<AppState>().setShowTagProjectFilters(value),
            ),
            AppListRow.toggle(
              title: 'Show task state tags',
              subtitle: 'Include READY, WAITING, SCHEDULED, and ACTIVE',
              value: appState.showBuiltinTagsInTaskList,
              onChanged: (value) =>
                  context.read<AppState>().setShowBuiltinTagsInTaskList(value),
            ),
          ]),

          const SizedBox(height: AppSpace.xl),

          const AppSectionHeader('Sync & Integration'),
          AppSectionCard.rows([
            AppListRow.toggle(
              title: 'Sync on start',
              subtitle: 'Automatically sync when the app opens',
              value: appState.syncOnStart,
              onChanged: (value) =>
                  context.read<AppState>().setSyncOnStart(value),
            ),
            AppListRow.toggle(
              title: 'Calendar sync',
              subtitle: currentProfile == null
                  ? 'Select a profile first'
                  : 'Mirror tasks to ${currentProfile.name}\'s calendar',
              value: calendarSyncOn,
              onChanged: currentProfile == null
                  ? null
                  : (value) => _handleCalendarToggle(context, value),
            ),
            if (currentProfile != null && calendarSyncOn) ...[
              AppValueRow(
                label: 'Calendar',
                icon: Icons.calendar_month_outlined,
                value: currentProfile.calendarName ?? 'Default',
                onTap: () => _chooseCalendar(context),
              ),
              AppValueRow(
                label: 'Reminder',
                icon: Icons.notifications_active_outlined,
                value: _formatReminder(currentProfile.calendarReminderMinutes),
                onTap: () => _chooseCalendarReminder(context),
              ),
            ],
            AppValueRow(
              label: 'Recurring instances ahead',
              value: currentProfile == null
                  ? '—'
                  : recurrenceLimit == 0
                  ? 'Off'
                  : '$recurrenceLimit',
              onTap: currentProfile == null
                  ? null
                  : () => _editRecurrenceLimit(context),
            ),
          ]),

          const SizedBox(height: AppSpace.xl),

          const AppSectionHeader('Security'),
          AppSectionCard.rows([
            AppListRow.toggle(
              icon: Icons.security_outlined,
              title: 'Trust user CA certificates',
              subtitle: 'Use CAs installed through Android Settings.',
              value: appState.trustUserCerts,
              onChanged: (value) => _handleTrustUserCerts(context, value),
            ),
          ]),

          const SizedBox(height: AppSpace.xl),

          const AppSectionHeader('Storage'),
          _buildStorageSection(context),

          const SizedBox(height: AppSpace.xl),

          const AppSectionHeader('Gestures'),
          AppSectionCard.rows([
            AppValueRow(
              label: 'Swipe right',
              value: _getActionName(appState.rightSwipeAction),
              onTap: () => _chooseSwipeAction(
                context,
                title: 'Swipe right',
                current: appState.rightSwipeAction,
                onPicked: appState.setRightSwipeAction,
              ),
            ),
            AppValueRow(
              label: 'Swipe left',
              value: _getActionName(appState.leftSwipeAction),
              onTap: () => _chooseSwipeAction(
                context,
                title: 'Swipe left',
                current: appState.leftSwipeAction,
                onPicked: appState.setLeftSwipeAction,
              ),
            ),
          ]),
        ],
      ),
    );
  }

  Future<void> _handleTrustUserCerts(BuildContext context, bool value) async {
    if (value) {
      final confirmed = await showDialog<bool>(
        context: context,
        builder: (dialogContext) => AlertDialog(
          title: const Text('Trust user certificates?'),
          content: const Text(
            'Only enable this if you installed the certificate yourself. '
            'User-installed CAs can be used to intercept HTTPS traffic.',
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(false),
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: () => Navigator.of(dialogContext).pop(true),
              child: const Text('Enable'),
            ),
          ],
        ),
      );
      if (confirmed != true || !context.mounted) return;
    }

    await context.read<AppState>().setTrustUserCerts(value);
    if (!context.mounted) return;

    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: const Text(
          'Taskdroid will close to apply the certificate trust change. '
          'Reopen it to continue.',
        ),
        duration: const Duration(seconds: 8),
        action: SnackBarAction(
          // ureq caches its roots for the lifetime of the process, so closing
          // the activity is not enough; the process itself must exit.
          label: 'Close',
          onPressed: () => exit(0),
        ),
      ),
    );
  }

  Future<void> _chooseSwipeAction(
    BuildContext context, {
    required String title,
    required SwipeAction current,
    required void Function(SwipeAction) onPicked,
  }) async {
    final picked = await showAppSheet<SwipeAction>(
      context,
      builder: (sheetContext) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          AppSheetHeader(title: title),
          for (final action in SwipeAction.values)
            ListTile(
              contentPadding: const EdgeInsets.symmetric(
                horizontal: AppSpace.lg,
              ),
              title: Text(_getActionName(action)),
              trailing: action == current ? const Icon(Icons.check) : null,
              onTap: () => Navigator.pop(sheetContext, action),
            ),
          const SizedBox(height: AppSpace.lg),
        ],
      ),
    );

    if (picked != null) onPicked(picked);
  }

  Widget _buildStorageSection(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    return FutureBuilder<String>(
      future: getGlobalStoragePath(),
      builder: (context, snapshot) {
        final basePath = snapshot.data ?? 'Loading...';
        return AppSectionCard.rows([
          AppListRow(
            title: 'Storage location',
            subtitle: basePath,
            subtitleMaxLines: 2,
            trailing: IconButton(
              onPressed: () => _copyStoragePath(context, basePath),
              icon: const Icon(Icons.copy_rounded, size: 18),
              tooltip: 'Copy path',
            ),
          ),
          AppListRow(
            title: 'Change storage location',
            subtitle: 'Choose from app-accessible folders only',
            trailing: Icon(
              Icons.chevron_right,
              size: 20,
              color: colorScheme.onSurfaceVariant,
            ),
            onTap: () => _selectStorageLocation(context),
          ),
          AppListRow(
            title: 'Reset to default',
            subtitle: 'Use the app data directory again',
            onTap: () => _resetStorageLocation(context),
          ),
        ]);
      },
    );
  }

  Future<void> _copyStoragePath(BuildContext context, String path) async {
    try {
      await Clipboard.setData(ClipboardData(text: path));
      if (!context.mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text('Storage path copied')));
    } catch (_) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Unable to access storage path')),
      );
    }
  }

  Future<void> _selectStorageLocation(BuildContext context) async {
    final profileState = context.read<ProfileState>();

    final locations = await getAvailableStorageLocations();
    if (!context.mounted) return;

    final currentPath = await getGlobalStoragePath();
    if (!context.mounted) return;

    final result = await showAppSheet<String>(
      context,
      builder: (ctx) {
        const tilePadding = EdgeInsets.symmetric(horizontal: AppSpace.lg);
        return ListView(
          shrinkWrap: true,
          padding: const EdgeInsets.only(bottom: AppSpace.xl),
          children: [
            const AppSheetHeader(title: 'Storage location'),
            for (final location in locations)
              ListTile(
                contentPadding: tilePadding,
                title: Text(location.label),
                subtitle: Text(
                  location.path,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                trailing: currentPath == location.path
                    ? const Icon(Icons.check_rounded)
                    : null,
                onTap: () => Navigator.pop(ctx, location.path),
              ),
            ListTile(
              contentPadding: tilePadding,
              leading: const Icon(Icons.folder_open_rounded),
              title: const Text('Pick a folder from device…'),
              subtitle: const Text('Browse internal storage'),
              onTap: () => Navigator.pop(ctx, '__picker__'),
            ),
          ],
        );
      },
    );

    if (!context.mounted || result == null) return;

    if (result == '__picker__') {
      await _pickCustomFolder(context);
      return;
    }

    final defaultPath = await getDefaultStoragePath();
    final normalizedPath = result == defaultPath ? null : result;

    if ((normalizedPath ?? defaultPath) == currentPath) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Storage location unchanged')),
      );
      return;
    }

    if (!context.mounted) return;
    await _applyStoragePath(context, normalizedPath, profileState);
  }

  Future<bool> _ensureWritable(Directory dir) async {
    try {
      if (!await dir.exists()) await dir.create(recursive: true);
      final probeFile = File('${dir.path}/.taskdroid_wtest');
      await probeFile.writeAsString('ok');
      await probeFile.delete();
      return true;
    } catch (_) {
      return false;
    }
  }

  Future<void> _pickCustomFolder(BuildContext context) async {
    final profileState = context.read<ProfileState>();

    final realPath = await pickStorageDirectory();
    if (!context.mounted || realPath == null) return;

    final dir = Directory(realPath);
    if (!await _ensureWritable(dir)) {
      if (!context.mounted) return;

      final granted = await StoragePermissions.requestPermission();
      if (!granted) {
        if (!context.mounted) return;
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text(
              'Cannot write to that folder without "All files access" permission',
            ),
          ),
        );
        return;
      }
      if (!context.mounted) return;

      if (!await _ensureWritable(dir)) {
        if (!context.mounted) return;
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Still unable to write to that folder')),
        );
        return;
      }
    }

    if (!context.mounted) return;
    await _applyStoragePath(context, realPath, profileState);
  }

  Future<void> _deleteOldProfileDirs(
    String oldPath,
    List<Profile> profiles,
  ) async {
    for (final profile in profiles) {
      final dirName = sanitizeProfileName(profile.name);
      final dir = Directory('$oldPath/$dirName/');
      if (await dir.exists()) {
        try {
          await dir.delete(recursive: true);
        } catch (e) {
          debugPrint('Failed to delete old dir for ${profile.id}: $e');
        }
      }
      final legacyDir = Directory('$oldPath/${profile.id}/');
      if (await legacyDir.exists()) {
        try {
          await legacyDir.delete(recursive: true);
        } catch (e) {
          debugPrint('Failed to delete legacy dir for ${profile.id}: $e');
        }
      }
    }
  }

  Future<void> _applyStoragePath(
    BuildContext context,
    String? path,
    ProfileState profileState,
  ) async {
    final oldPath = await getGlobalStoragePath();
    final newPath = path ?? await getDefaultStoragePath();
    if (oldPath == newPath) return;
    if (!context.mounted) return;

    bool copyData = true;
    bool deleteOld = false;

    final action = await showDialog<String>(
      context: context,
      barrierDismissible: false,
      builder: (ctx) {
        return StatefulBuilder(
          builder: (ctx, setDialogState) {
            return AlertDialog(
              title: const Text('Change storage location'),
              content: SingleChildScrollView(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text('Current: $oldPath'),
                    const SizedBox(height: AppSpace.xs),
                    Text('New:    $newPath'),
                    const SizedBox(height: AppSpace.lg),
                    CheckboxListTile(
                      title: const Text('Copy profile data to new location'),
                      subtitle: const Text(
                        'Migrate TaskChampion databases to the new path',
                      ),
                      value: copyData,
                      contentPadding: EdgeInsets.zero,
                      onChanged: (v) =>
                          setDialogState(() => copyData = v ?? true),
                    ),
                    CheckboxListTile(
                      title: const Text(
                        'Delete profile folders from old location',
                      ),
                      subtitle: const Text('Only available when copying data'),
                      value: deleteOld,
                      contentPadding: EdgeInsets.zero,
                      onChanged: copyData
                          ? (v) => setDialogState(() => deleteOld = v ?? false)
                          : null,
                    ),
                    const SizedBox(height: AppSpace.md),
                    Text(
                      'The app will restart for changes to take effect.',
                      style: Theme.of(ctx).textTheme.bodySmall?.copyWith(
                        color: Theme.of(ctx).colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              actions: [
                TextButton(
                  onPressed: () => Navigator.pop(ctx, null),
                  child: const Text('Cancel'),
                ),
                FilledButton(
                  onPressed: () => Navigator.pop(ctx, 'apply'),
                  child: const Text('Apply & Restart'),
                ),
              ],
            );
          },
        );
      },
    );

    if (!context.mounted || action != 'apply') return;

    if (copyData) {
      final failures = await migrateProfilesToNewPath(
        oldPath: oldPath,
        newPath: newPath,
        profiles: profileState.profiles,
        deleteSource: deleteOld,
      );

      if (failures.isNotEmpty) {
        if (!context.mounted) return;
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Migration failed for one or more profiles'),
          ),
        );
        return;
      }

      if (deleteOld) {
        final migratedProfiles = profileState.profiles
            .where((profile) => !failures.contains(profile))
            .toList();
        await _deleteOldProfileDirs(oldPath, migratedProfiles);
      }
    }

    await setGlobalStoragePath(path);
    if (!context.mounted) return;

    ScaffoldMessenger.of(context)
        .showSnackBar(const SnackBar(content: Text('Restarting…')));
    await Future.delayed(const Duration(milliseconds: 800));
    await SystemNavigator.pop();
  }

  Future<void> _resetStorageLocation(BuildContext context) async {
    final profileState = context.read<ProfileState>();

    await _applyStoragePath(context, null, profileState);
  }

  String _formatReminder(int? minutes) {
    if (minutes == null) return 'No reminder';
    if (minutes == 0) return 'At event start';
    if (minutes == 60) return '1 hour before';
    return '$minutes minutes before';
  }

  Future<void> _chooseCalendar(BuildContext context) async {
    final profileState = context.read<ProfileState>();
    final calendarService = CalendarService();
    final hasPermission = await calendarService.requestPermissions();
    if (!context.mounted) return;

    if (!hasPermission) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Calendar permission is required to choose a calendar'),
        ),
      );
      return;
    }

    final calendars = await calendarService.listCalendars();
    if (!context.mounted) return;

    if (calendars.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('No writable calendars found')),
      );
      return;
    }

    final selected = await showAppSheet<_CalendarChoice>(
      context,
      builder: (sheetContext) => ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.only(bottom: AppSpace.lg),
        children: [
          const AppSheetHeader(title: 'Calendar'),
          ListTile(
            contentPadding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
            leading: const Icon(Icons.auto_awesome_outlined),
            title: const Text('Default writable calendar'),
            subtitle: const Text('Use Android primary calendar when possible'),
            onTap: () =>
                Navigator.pop(sheetContext, const _CalendarChoice.useDefault()),
          ),
          for (final calendar in calendars)
            ListTile(
              contentPadding: const EdgeInsets.symmetric(
                horizontal: AppSpace.lg,
              ),
              title: Text(calendar.name),
              subtitle: Text(
                [
                  if (calendar.accountName.isNotEmpty) calendar.accountName,
                  if (calendar.isPrimary) 'Primary',
                ].join(' • '),
              ),
              trailing: profileState.currentProfile?.calendarId == calendar.id
                  ? const Icon(Icons.check)
                  : null,
              onTap: () => Navigator.pop(
                sheetContext,
                _CalendarChoice.selected(calendar),
              ),
            ),
        ],
      ),
    );

    if (selected == null || !context.mounted) return;
    await profileState.setCalendarForCurrentProfile(
      calendarId: selected.calendar?.id,
      calendarName: selected.calendar?.name,
    );
    if (!context.mounted) return;
    await _resyncCalendarIfEnabled(context);
  }

  Future<void> _chooseCalendarReminder(BuildContext context) async {
    final profileState = context.read<ProfileState>();
    final current = profileState.currentProfile?.calendarReminderMinutes;
    const tilePadding = EdgeInsets.symmetric(horizontal: AppSpace.lg);
    final selected = await showAppSheet<int>(
      context,
      // A list, not a Column: seven options can outgrow the default sheet
      // height on short screens, so it has to be able to scroll.
      builder: (sheetContext) => ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.only(bottom: AppSpace.lg),
        children: [
          const AppSheetHeader(title: 'Calendar reminder'),
          ListTile(
            contentPadding: tilePadding,
            title: const Text('No reminder'),
            trailing: current == null ? const Icon(Icons.check) : null,
            onTap: () => Navigator.pop(sheetContext, -1),
          ),
          for (final minutes in const [0, 5, 10, 15, 30, 60])
            ListTile(
              contentPadding: tilePadding,
              title: Text(_formatReminder(minutes)),
              trailing: current == minutes ? const Icon(Icons.check) : null,
              onTap: () => Navigator.pop(sheetContext, minutes),
            ),
        ],
      ),
    );

    if (selected == null || !context.mounted) return;
    await profileState.setCalendarReminderForCurrentProfile(
      selected < 0 ? null : selected,
    );
    if (!context.mounted) return;
    await _resyncCalendarIfEnabled(context);
  }

  Future<void> _resyncCalendarIfEnabled(BuildContext context) async {
    final profileState = context.read<ProfileState>();
    final profile = profileState.currentProfile;
    if (profile == null || !profile.calendarSync) return;

    final taskState = context.read<TaskState>();
    await taskState.loadProfile(profile);
    taskState.refreshCalendarConfig(profile);
    await taskState.refreshPendingTasks();

    final calendars = await CalendarService().listCalendars();
    final calendarExists =
        profile.calendarId == null ||
        calendars.any((c) => c.id == profile.calendarId);
    Profile? effectiveProfile = profile;
    if (!calendarExists) {
      final fallback = calendars.isNotEmpty ? calendars.first : null;
      await profileState.setCalendarForCurrentProfile(
        calendarId: fallback?.id,
        calendarName: fallback?.name,
      );
      if (!context.mounted) return;
      effectiveProfile = profileState.currentProfile;
      if (effectiveProfile != null) {
        taskState.refreshCalendarConfig(effectiveProfile);
      }
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            fallback == null
                ? 'Selected calendar no longer exists. Remove it from settings to continue.'
                : 'Selected calendar no longer exists. Using "${fallback.name}" instead.',
          ),
        ),
      );
    }

    if (effectiveProfile == null) return;
    final allTasksToSync = [
      ...taskState.pendingTasks,
      ...taskState.waitingTasks,
      ...taskState.scheduledTasks,
    ];
    await CalendarService().batchSync(
      allTasksToSync,
      calendarId: effectiveProfile.calendarId,
      reminderMinutes: effectiveProfile.calendarReminderMinutes,
    );
  }

  Future<void> _handleCalendarToggle(BuildContext context, bool enabled) async {
    final profileState = context.read<ProfileState>();
    final taskState = context.read<TaskState>();
    final calendarService = CalendarService();

    if (enabled) {
      final hasPermission = await calendarService.requestPermissions();
      if (!context.mounted) return;

      if (!hasPermission) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Calendar permission is required to enable sync'),
          ),
        );
        return;
      }

      await profileState.setCalendarSyncForCurrentProfile(true);
      if (!context.mounted) return;

      // reload tasks and perform batch sync
      final currentP = profileState.currentProfile;
      if (currentP != null) {
        await taskState.loadProfile(currentP);
        taskState.refreshCalendarConfig(currentP);
        await taskState.refreshPendingTasks();

        final allTasksToSync = [
          ...taskState.pendingTasks,
          ...taskState.waitingTasks,
          ...taskState.scheduledTasks,
        ];
        await calendarService.batchSync(
          allTasksToSync,
          calendarId: currentP.calendarId,
          reminderMinutes: currentP.calendarReminderMinutes,
        );
      }

      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Calendar sync enabled. Tasks are mirroring now.'),
        ),
      );
    } else {
      final shouldDelete = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: const Text('Remove Calendar Events?'),
          content: const Text(
            'Do you want to clear all Taskdroid events from your system calendar?',
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx, false),
              child: const Text('Keep Events'),
            ),
            FilledButton.tonal(
              onPressed: () => Navigator.pop(ctx, true),
              style: FilledButton.styleFrom(
                foregroundColor: Theme.of(context).colorScheme.error,
                backgroundColor: Theme.of(context).colorScheme.errorContainer,
              ),
              child: const Text('Remove All'),
            ),
          ],
        ),
      );

      if (!context.mounted) return;

      if (shouldDelete == true) {
        final count = await calendarService.deleteAllEvents();
        if (context.mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(content: Text('Removed $count events from calendar')),
          );
        }
      }

      await profileState.setCalendarSyncForCurrentProfile(false);
    }
  }

  Future<void> _editRecurrenceLimit(BuildContext context) async {
    final current = context.read<TaskState>().recurrenceLimit;
    final result = await showAppSheet<int>(
      context,
      scrollControlled: true,
      builder: (_) => RecurrenceLimitSheet(currentValue: current),
    );
    if (result == null || !context.mounted) return;
    await context.read<ProfileState>().setRecurrenceLimitForCurrentProfile(
      result,
    );
    if (!context.mounted) return;
    final error = await context.read<TaskState>().setRecurrenceLimit(result);
    if (!context.mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          error ??
              (result == 0
                  ? 'Recurring instance generation disabled'
                  : 'Recurring instance limit set to $result'),
        ),
      ),
    );
  }
}

class _CalendarChoice {
  final CalendarInfo? calendar;

  const _CalendarChoice.useDefault() : calendar = null;

  const _CalendarChoice.selected(this.calendar);
}

/// Edits the recurring-instance limit. Pops with the new limit, or `null` on
/// cancel; Save stays disabled until the text is a whole number from 0 to 128.
@visibleForTesting
class RecurrenceLimitSheet extends StatefulWidget {
  const RecurrenceLimitSheet({super.key, required this.currentValue});

  final int currentValue;

  @override
  State<RecurrenceLimitSheet> createState() => _RecurrenceLimitSheetState();
}

class _RecurrenceLimitSheetState extends State<RecurrenceLimitSheet> {
  late final TextEditingController _controller;

  @override
  void initState() {
    super.initState();
    _controller = TextEditingController(text: widget.currentValue.toString());
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  static int? _parse(String text) {
    final parsed = int.tryParse(text.trim());
    if (parsed == null || parsed < 0 || parsed > 128) return null;
    return parsed;
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        ValueListenableBuilder<TextEditingValue>(
          valueListenable: _controller,
          builder: (context, value, _) {
            final parsed = _parse(value.text);
            return AppSheetActionBar(
              title: 'Recurring instances',
              onCancel: () => Navigator.pop(context),
              actionLabel: 'Save',
              onAction: parsed == null
                  ? null
                  : () => Navigator.pop(context, parsed),
            );
          },
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(
            AppSpace.lg,
            AppSpace.md,
            AppSpace.lg,
            AppSpace.xl,
          ),
          // Matches the task editor's borderless description field.
          child: TextField(
            controller: _controller,
            autofocus: true,
            keyboardType: TextInputType.number,
            style: theme.textTheme.titleLarge,
            decoration: const InputDecoration(
              helperText: '0–128, 0 turns generation off',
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
