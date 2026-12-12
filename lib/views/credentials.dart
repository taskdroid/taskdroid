import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/services/profile_storage.dart';
import 'package:taskdroid/services/taskrc_config_service.dart';
import 'package:taskdroid/src/rust/api.dart' hide ServerTestResult;
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/app_drawer.dart';
import 'package:taskdroid/widgets/common/app_section_card.dart';
import 'package:taskdroid/widgets/common/app_section_header.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';
import 'package:taskdroid/widgets/common/app_value_row.dart';
import 'package:taskdroid/widgets/server_test_result.dart';
import 'package:uuid/uuid.dart';

class CredentialsPage extends StatefulWidget {
  const CredentialsPage({super.key});

  @override
  State<CredentialsPage> createState() => _CredentialsPageState();
}

class _CredentialsPageState extends State<CredentialsPage> {
  final _nameController = TextEditingController();
  final _uuidController = TextEditingController();
  final _secretController = TextEditingController();
  final _serverUrlController = TextEditingController();
  final _formKey = GlobalKey<FormState>();

  bool _isLoading = false;
  bool _isTesting = false;
  bool _testSuccess = false;
  String? _testResult;
  bool _isEditing = false;
  String? _editingProfileId;
  ProfileState? _profileState;

  Map<String, String> _configValues = {};
  bool _configLoading = false;
  String? _configPath;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      _profileState = context.read<ProfileState>();
      _profileState!.addListener(_onProfileStateChanged);
      _loadCurrentProfile();
    });
  }

  void _onProfileStateChanged() {
    if (!mounted) return;
    _loadCurrentProfile();
  }

  void _loadCurrentProfile() {
    final profileState = context.read<ProfileState>();
    final profile = profileState.currentProfile;

    if (profile != null && _editingProfileId != profile.id) {
      setState(() {
        _nameController.text = profile.name;
        _uuidController.text = profile.uuid;
        _secretController.text = profile.secret;
        _serverUrlController.text = profile.serverUrl;
        _editingProfileId = profile.id;
        _isEditing = true;
        _testSuccess = false;
        _testResult = null;
      });
      _loadConfig(profile);
    } else if (profile == null && _isEditing) {
      _clearForm();
    }
  }

  void _clearForm() {
    setState(() {
      _nameController.clear();
      _uuidController.clear();
      _secretController.clear();
      _serverUrlController.clear();
      _editingProfileId = null;
      _isEditing = false;
      _testSuccess = false;
      _testResult = null;
      _configValues = {};
      _configPath = null;
      _configLoading = false;
    });
  }

  Future<void> _saveProfile() async {
    if (_formKey.currentState?.validate() != true) return;

    setState(() => _isLoading = true);

    final profileState = context.read<ProfileState>();
    final nameError = _validateProfileName(profileState);
    if (nameError != null) {
      if (!mounted) return;
      setState(() => _isLoading = false);
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(nameError)));
      return;
    }
    final existingProfile = profileState.currentProfile;
    final profile = Profile(
      id: _editingProfileId ?? const Uuid().v4(),
      name: _nameController.text.trim(),
      uuid: _uuidController.text.trim(),
      secret: _secretController.text,
      serverUrl: _serverUrlController.text.trim(),
      calendarSync: existingProfile?.calendarSync ?? false,
      recurrenceLimit: existingProfile?.recurrenceLimit ?? 1,
    );

    if (_isEditing) {
      final ok = await profileState.updateProfile(profile);
      if (!ok) {
        if (!mounted) return;
        setState(() => _isLoading = false);
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Profile name conflicts with an existing folder'),
          ),
        );
        return;
      }
    } else {
      await profileState.addProfile(profile);
      await profileState.setCurrentProfile(profile.id);
    }

    if (!mounted) return;
    setState(() => _isLoading = false);

    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(_isEditing ? 'Profile updated' : 'Profile created'),
        behavior: SnackBarBehavior.floating,
      ),
    );
  }

  String? _validateProfileName(ProfileState profileState) {
    final trimmed = _nameController.text.trim();
    if (trimmed.isEmpty) return null;

    final sanitized = sanitizeProfileName(trimmed);
    for (final profile in profileState.profiles) {
      if (_isEditing && profile.id == _editingProfileId) continue;
      if (sanitizeProfileName(profile.name) == sanitized) {
        return 'Profile name conflicts with an existing folder name';
      }
    }
    return null;
  }

  Future<void> _testServer() async {
    final serverUrl = _serverUrlController.text.trim();
    if (serverUrl.isEmpty) {
      setState(() {
        _testSuccess = false;
        _testResult = 'Please enter a server URL first';
      });
      return;
    }

    setState(() {
      _isTesting = true;
      _testSuccess = false;
      _testResult = null;
    });

    try {
      final result = await testServer(url: serverUrl);
      if (!mounted) return;
      setState(() {
        _testSuccess = result.success;
        _testResult = result.message;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _testSuccess = false;
        _testResult = 'Error: Connection failed: $e';
      });
    } finally {
      if (mounted) {
        setState(() => _isTesting = false);
      }
    }
  }

  Future<void> _loadConfig(Profile profile) async {
    setState(() => _configLoading = true);
    try {
      final taskState = context.read<TaskState>();
      if (taskState.currentProfileId != profile.id) {
        await taskState.loadProfile(profile, forceReload: true);
      }
      if (!mounted) return;
      final tm = taskState.taskManager;
      if (tm != null) {
        final service = TaskrcConfigService(tm);
        final values = await service.getAllConfig();
        final path = await TaskrcConfigService.resolveTaskrcPath(profile);
        if (!mounted) return;
        setState(() {
          _configValues = values;
          _configPath = path;
        });
      } else if (mounted) {
        setState(() {
          _configValues = {};
          _configPath = null;
        });
      }
    } catch (e) {
      debugPrint('Failed to load config: $e');
    } finally {
      if (mounted) setState(() => _configLoading = false);
    }
  }

  Future<void> _deleteCurrentProfile() async {
    if (_editingProfileId == null) return;

    final profileState = context.read<ProfileState>();
    final theme = Theme.of(context);

    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Delete Profile?'),
        content: const Text(
          'This will permanently delete the profile and its task data from the current storage location.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          FilledButton.tonal(
            onPressed: () => Navigator.pop(context, true),
            style: FilledButton.styleFrom(
              backgroundColor: theme.colorScheme.errorContainer,
              foregroundColor: theme.colorScheme.error,
            ),
            child: const Text('Delete'),
          ),
        ],
      ),
    );

    if (confirmed == true && mounted) {
      await profileState.deleteProfile(_editingProfileId!);
      if (mounted) _clearForm();
    }
  }

  @override
  void dispose() {
    _profileState?.removeListener(_onProfileStateChanged);
    _nameController.dispose();
    _uuidController.dispose();
    _secretController.dispose();
    _serverUrlController.dispose();
    super.dispose();
  }

  /// Opens the profile picker sheet. Picking a profile loads it, exactly as
  /// the old dropdown did; picking New profile clears the form.
  Future<void> _pickProfile(ProfileState profileState) async {
    const newProfile = '__new__';
    const tilePadding = EdgeInsets.symmetric(horizontal: AppSpace.lg);

    final picked = await showAppSheet<String>(
      context,
      scrollControlled: true,
      builder: (sheetContext) => ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.only(bottom: AppSpace.lg),
        children: [
          const AppSheetHeader(title: 'Switch profile'),
          for (final profile in profileState.profiles)
            ListTile(
              contentPadding: tilePadding,
              title: Text(profile.name),
              trailing: _isEditing && profile.id == _editingProfileId
                  ? const Icon(Icons.check)
                  : null,
              onTap: () => Navigator.pop(sheetContext, profile.id),
            ),
          ListTile(
            contentPadding: tilePadding,
            leading: const Icon(Icons.add),
            title: const Text('New profile'),
            onTap: () => Navigator.pop(sheetContext, newProfile),
          ),
        ],
      ),
    );

    if (picked == null || !mounted) return;
    if (picked == newProfile) {
      _clearForm();
      return;
    }
    // The dropdown only fired on a change, so re-picking the profile being
    // edited does nothing.
    if (_isEditing &&
        picked == _editingProfileId &&
        picked == profileState.currentProfileId) {
      return;
    }

    final profile = profileState.profiles.firstWhere((p) => p.id == picked);
    await context.read<TaskState>().loadProfile(profile, forceReload: true);
    if (!mounted) return;
    await profileState.setCurrentProfile(picked);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final buttonStyle = ButtonStyle(
      shape: const WidgetStatePropertyAll(StadiumBorder()),
      minimumSize: const WidgetStatePropertyAll(Size.fromHeight(AppRow.single)),
    );

    return Scaffold(
      appBar: AppBar(
        title: const Text('Profiles & Sync'),
        actions: [
          if (_isEditing)
            IconButton(
              icon: Icon(Icons.delete_outline, color: colorScheme.error),
              onPressed: _deleteCurrentProfile,
              tooltip: 'Delete Profile',
            ),
          const SizedBox(width: AppSpace.sm),
        ],
      ),
      drawer: const AppDrawer(currentRoute: '/credentials'),
      body: Consumer<ProfileState>(
        builder: (context, profileState, _) {
          String? editingName;
          if (_isEditing) {
            for (final p in profileState.profiles) {
              if (p.id == _editingProfileId) editingName = p.name;
            }
          }

          return SingleChildScrollView(
            keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
            padding: const EdgeInsets.fromLTRB(
              AppSpace.lg,
              AppSpace.sm,
              AppSpace.lg,
              AppSpace.xl,
            ),
            child: Form(
              key: _formKey,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const AppSectionHeader('Active Profile'),
                  AppSectionCard(
                    child: AppValueRow(
                      label: 'Profile',
                      icon: Icons.person_pin_outlined,
                      value: editingName ?? 'New profile',
                      onTap: () => _pickProfile(profileState),
                    ),
                  ),

                  const SizedBox(height: AppSpace.xl),

                  const AppSectionHeader('Profile Configuration'),
                  AppSectionCard(
                    padding: const EdgeInsets.all(AppSpace.lg),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        TextFormField(
                          controller: _nameController,
                          decoration: const InputDecoration(
                            labelText: 'Profile Name',
                            prefixIcon: Icon(Icons.badge_outlined),
                            hintText: 'e.g., Work, Personal',
                          ),
                          validator: (v) {
                            if (v == null || v.trim().isEmpty) {
                              return 'Required';
                            }
                            final conflict = _validateProfileName(
                              context.read<ProfileState>(),
                            );
                            return conflict;
                          },
                        ),
                        const SizedBox(height: AppSpace.md),
                        TextFormField(
                          controller: _uuidController,
                          decoration: const InputDecoration(
                            labelText: 'Client UUID (Optional)',
                            prefixIcon: Icon(Icons.fingerprint),
                          ),
                        ),
                        const SizedBox(height: AppSpace.md),
                        TextFormField(
                          controller: _secretController,
                          decoration: const InputDecoration(
                            labelText: 'Encryption Secret (Optional)',
                            prefixIcon: Icon(Icons.key_outlined),
                          ),
                          obscureText: true,
                        ),
                        const SizedBox(height: AppSpace.md),
                        TextFormField(
                          controller: _serverUrlController,
                          decoration: const InputDecoration(
                            labelText: 'Server URL (Optional)',
                            prefixIcon: Icon(Icons.dns_outlined),
                            hintText: 'https://sync.example.com',
                          ),
                          keyboardType: TextInputType.url,
                        ),

                        if (_testResult != null) ...[
                          const SizedBox(height: AppSpace.md),
                          ServerTestResult(
                            message: _testResult!,
                            success: _testSuccess,
                          ),
                        ],

                        const SizedBox(height: AppSpace.lg),

                        Row(
                          children: [
                            Expanded(
                              child: OutlinedButton.icon(
                                onPressed: _isTesting ? null : _testServer,
                                icon: _isTesting
                                    ? const SizedBox(
                                        width: 18,
                                        height: 18,
                                        child: CircularProgressIndicator(
                                          strokeWidth: 2,
                                        ),
                                      )
                                    : const Icon(Icons.network_check, size: 18),
                                label: const Text('Test Server'),
                                style: buttonStyle,
                              ),
                            ),
                            const SizedBox(width: AppSpace.md),
                            Expanded(
                              child: FilledButton.icon(
                                onPressed: _isLoading ? null : _saveProfile,
                                icon: _isLoading
                                    ? SizedBox(
                                        width: 18,
                                        height: 18,
                                        child: CircularProgressIndicator(
                                          strokeWidth: 2,
                                          color: colorScheme.onPrimary,
                                        ),
                                      )
                                    : const Icon(Icons.save_outlined, size: 18),
                                label: Text(_isEditing ? 'Update' : 'Save'),
                                style: buttonStyle,
                              ),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),

                  const SizedBox(height: AppSpace.xl),

                  const AppSectionHeader('Taskwarrior Config'),
                  _buildConfigSection(context, profileState, buttonStyle),
                ],
              ),
            ),
          );
        },
      ),
    );
  }

  Widget _buildConfigSection(
    BuildContext context,
    ProfileState profileState,
    ButtonStyle buttonStyle,
  ) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final mutedBody = theme.textTheme.bodyMedium?.copyWith(
      color: colorScheme.onSurfaceVariant,
    );
    final profile = profileState.currentProfile;

    if (profile == null || !_isEditing || _editingProfileId != profile.id) {
      return AppSectionCard(
        padding: const EdgeInsets.all(AppSpace.lg),
        child: Text('Select a profile to view config', style: mutedBody),
      );
    }

    final taskState = context.read<TaskState>();
    final canAccessConfig = taskState.taskManager != null;
    final hasConfig = _configValues.isNotEmpty;
    final isLoaded = !_configLoading;

    return AppSectionCard(
      padding: const EdgeInsets.all(AppSpace.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // display file path
          Row(
            children: [
              Icon(
                Icons.description_outlined,
                size: 18,
                color: colorScheme.primary,
              ),
              const SizedBox(width: AppSpace.sm),
              Expanded(
                child: Text(
                  _configPath ?? 'taskrc',
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: colorScheme.onSurfaceVariant,
                    fontFamily: 'monospace',
                  ),
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
            ],
          ),
          const SizedBox(height: AppSpace.xs),
          Text(
            'Taskwarrior-compatible config file in your profile data directory',
            style: theme.textTheme.bodySmall?.copyWith(
              color: colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: AppSpace.lg),

          if (!isLoaded)
            const Center(
              child: Padding(
                padding: EdgeInsets.all(AppSpace.lg),
                child: CircularProgressIndicator(strokeWidth: 2),
              ),
            )
          else if (!canAccessConfig)
            Text('Load a profile to access config', style: mutedBody)
          else if (!hasConfig)
            Text('No config loaded', style: mutedBody)
          else
            _buildConfigEntries(context),

          const SizedBox(height: AppSpace.lg),

          // action buttons
          Row(
            children: [
              Expanded(
                child: OutlinedButton.icon(
                  onPressed: canAccessConfig && hasConfig
                      ? () => _showConfigEditor(context)
                      : null,
                  icon: const Icon(Icons.edit_outlined, size: 16),
                  label: const Text('Edit Config'),
                  style: buttonStyle,
                ),
              ),
              const SizedBox(width: AppSpace.md),
              Expanded(
                child: OutlinedButton.icon(
                  onPressed: () => _showRawConfigEditor(context, profile),
                  icon: const Icon(Icons.code, size: 16),
                  label: const Text('View Raw'),
                  style: buttonStyle,
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildConfigEntries(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final keyStyle = theme.textTheme.bodySmall?.copyWith(
      fontFamily: 'monospace',
    );
    final valueStyle = keyStyle?.copyWith(
      fontWeight: FontWeight.w600,
      color: colorScheme.primary,
    );
    final priorityKeys = [
      'urgency.due.coefficient',
      'urgency.active.coefficient',
      'urgency.blocking.coefficient',
      'urgency.scheduled.coefficient',
      'urgency.age.coefficient',
      'urgency.uda.priority.H.coefficient',
      'urgency.uda.priority.M.coefficient',
      'urgency.uda.priority.L.coefficient',
    ];

    final entries = <Widget>[];
    for (final key in priorityKeys) {
      final value = _configValues[key];
      if (value != null) {
        entries.add(
          InkWell(
            onTap: () => _editConfigValue(context, key, value),
            child: ConstrainedBox(
              constraints: const BoxConstraints(
                minHeight: AppSpace.xl + AppSpace.lg,
              ),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: AppSpace.xs),
                child: Row(
                  children: [
                    // Values are short numbers, so the key takes the rest.
                    Expanded(
                      child: Text(
                        key,
                        style: keyStyle,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                    const SizedBox(width: AppSpace.sm),
                    Text(value, style: valueStyle, textAlign: TextAlign.right),
                    const SizedBox(width: AppSpace.sm),
                    Icon(
                      Icons.edit_outlined,
                      size: 16,
                      color: colorScheme.onSurfaceVariant,
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
      }
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: entries,
    );
  }

  Future<void> _editConfigValue(
    BuildContext context,
    String key,
    String currentValue,
  ) async {
    final newValue = await showAppSheet<String>(
      context,
      scrollControlled: true,
      builder: (_) =>
          _ConfigValueSheet(configKey: key, currentValue: currentValue),
    );

    if (newValue != null && newValue != currentValue) {
      if (!context.mounted) return;
      try {
        final taskState = context.read<TaskState>();
        if (taskState.taskManager == null) return;
        final service = TaskrcConfigService(taskState.taskManager!);
        await service.setConfigValue(key, newValue);
        if (!context.mounted) return;
        setState(() => _configValues[key] = newValue);
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Updated $key'),
            behavior: SnackBarBehavior.floating,
          ),
        );
      } catch (e) {
        if (!context.mounted) return;
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Failed to update: $e'),
            behavior: SnackBarBehavior.floating,
          ),
        );
      }
    }
  }

  Future<void> _showConfigEditor(BuildContext context) async {
    final configList = _configValues.entries.toList()
      ..sort((a, b) => a.key.compareTo(b.key));

    final selected = await showAppSheet<MapEntry<String, String>>(
      context,
      scrollControlled: true,
      heightFactor: 0.7,
      builder: (ctx) {
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const AppSheetHeader(
              title: 'Config Values',
              subtitle: 'Tap a value to edit',
            ),
            Expanded(
              child: ListView.builder(
                padding: const EdgeInsets.only(bottom: AppSpace.lg),
                itemCount: configList.length,
                itemBuilder: (context, index) {
                  final entry = configList[index];
                  final theme = Theme.of(context);
                  final mono = theme.textTheme.bodySmall?.copyWith(
                    fontFamily: 'monospace',
                  );
                  return ListTile(
                    dense: true,
                    contentPadding: const EdgeInsets.symmetric(
                      horizontal: AppSpace.lg,
                    ),
                    title: Text(entry.key, style: mono),
                    subtitle: Text(
                      entry.value,
                      style: mono?.copyWith(color: theme.colorScheme.primary),
                    ),
                    trailing: const Icon(Icons.edit_outlined, size: 16),
                    onTap: () =>
                        Navigator.pop(ctx, MapEntry(entry.key, entry.value)),
                  );
                },
              ),
            ),
          ],
        );
      },
    );

    if (selected == null || !context.mounted) return;
    _editConfigValue(context, selected.key, selected.value);
  }

  Future<void> _showRawConfigEditor(
    BuildContext context,
    Profile profile,
  ) async {
    final rawContent = await TaskrcConfigService.readRawContent(profile);
    if (!context.mounted) return;
    final result = await showAppSheet<String>(
      context,
      scrollControlled: true,
      heightFactor: 0.9,
      builder: (_) => _RawConfigEditorSheet(initialContent: rawContent ?? ''),
    );

    if (result != null && result != (rawContent ?? '')) {
      if (!context.mounted) return;
      final taskState = context.read<TaskState>();
      final tm = taskState.taskManager;
      final issues = tm == null
          ? <ConfigIssue>[]
          : await TaskrcConfigService(tm).validateTaskrc(result);
      if (!context.mounted) return;
      if (issues.isNotEmpty) {
        final proceed = await _showValidationWarning(context, issues);
        if (!proceed || !context.mounted) return;
      }

      final ok = await TaskrcConfigService.writeRawContent(profile, result);
      if (!context.mounted) return;
      if (ok) {
        try {
          final taskState = context.read<TaskState>();
          await taskState.loadProfile(profile, forceReload: true);
          await _loadConfig(profile);
        } catch (_) {}
        if (!context.mounted) return;
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Config saved.'),
            behavior: SnackBarBehavior.floating,
          ),
        );
      } else {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(const SnackBar(content: Text('Failed to write config')));
      }
    }
  }

  Future<bool> _showValidationWarning(
    BuildContext context,
    List<ConfigIssue> issues,
  ) async {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Row(
          children: [
            Icon(
              Icons.warning_amber_rounded,
              color: colorScheme.tertiary,
              size: 24,
            ),
            const SizedBox(width: AppSpace.sm),
            Text('Config Issues', style: theme.textTheme.titleMedium),
          ],
        ),
        content: ConstrainedBox(
          constraints: const BoxConstraints(maxHeight: 320),
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  '${issues.length} issue${issues.length == 1 ? '' : 's'} found:',
                  style: theme.textTheme.bodyMedium?.copyWith(
                    fontWeight: FontWeight.w600,
                    color: colorScheme.onSurfaceVariant,
                  ),
                ),
                const SizedBox(height: AppSpace.md),
                for (final issue in issues)
                  Padding(
                    padding: const EdgeInsets.only(bottom: AppSpace.sm),
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'L${issue.line}:',
                          style: theme.textTheme.bodySmall?.copyWith(
                            fontFamily: 'monospace',
                            color: colorScheme.onSurfaceVariant,
                          ),
                        ),
                        const SizedBox(width: AppSpace.sm),
                        Expanded(
                          child: Text(
                            issue.message,
                            style: theme.textTheme.bodyMedium,
                          ),
                        ),
                      ],
                    ),
                  ),
                const SizedBox(height: AppSpace.sm),
                Text(
                  'These lines will be ignored. Save anyway?',
                  style: theme.textTheme.bodyMedium?.copyWith(
                    color: colorScheme.onSurfaceVariant,
                    fontStyle: FontStyle.italic,
                  ),
                ),
              ],
            ),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: const Text('Save Anyway'),
          ),
        ],
      ),
    );
    return confirmed ?? false;
  }
}

/// The borderless field style shared with the task editor's description.
const _borderlessDecoration = InputDecoration(
  isCollapsed: true,
  filled: false,
  contentPadding: EdgeInsets.zero,
  border: InputBorder.none,
  enabledBorder: InputBorder.none,
  focusedBorder: InputBorder.none,
  disabledBorder: InputBorder.none,
  errorBorder: InputBorder.none,
  focusedErrorBorder: InputBorder.none,
);

/// Edits one config value. Pops with the new text, or `null` on cancel.
class _ConfigValueSheet extends StatefulWidget {
  const _ConfigValueSheet({
    required this.configKey,
    required this.currentValue,
  });

  final String configKey;
  final String currentValue;

  @override
  State<_ConfigValueSheet> createState() => _ConfigValueSheetState();
}

class _ConfigValueSheetState extends State<_ConfigValueSheet> {
  late final TextEditingController _controller;

  @override
  void initState() {
    super.initState();
    _controller = TextEditingController(text: widget.currentValue);
  }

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
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        AppSheetActionBar(
          title: 'Edit value',
          onCancel: () => Navigator.pop(context),
          actionLabel: 'Save',
          onAction: () => Navigator.pop(context, _controller.text),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(
            AppSpace.lg,
            AppSpace.sm,
            AppSpace.lg,
            AppSpace.xl,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                widget.configKey,
                style: theme.textTheme.bodySmall?.copyWith(
                  fontFamily: 'monospace',
                  color: theme.colorScheme.onSurfaceVariant,
                ),
              ),
              const SizedBox(height: AppSpace.md),
              TextField(
                controller: _controller,
                autofocus: true,
                style: theme.textTheme.titleLarge,
                decoration: _borderlessDecoration,
              ),
            ],
          ),
        ),
      ],
    );
  }
}

/// Edits the raw taskrc. Pops with the new content, or `null` on cancel.
class _RawConfigEditorSheet extends StatefulWidget {
  const _RawConfigEditorSheet({required this.initialContent});

  final String initialContent;

  @override
  State<_RawConfigEditorSheet> createState() => _RawConfigEditorSheetState();
}

class _RawConfigEditorSheetState extends State<_RawConfigEditorSheet> {
  late final TextEditingController _controller;

  @override
  void initState() {
    super.initState();
    _controller = TextEditingController(text: widget.initialContent);
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        AppSheetActionBar(
          title: 'taskrc',
          onCancel: () => Navigator.pop(context),
          actionLabel: 'Save',
          onAction: () => Navigator.pop(context, _controller.text),
        ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: AppSpace.sm),
          child: Align(
            alignment: Alignment.centerRight,
            child: TextButton.icon(
              icon: const Icon(Icons.copy, size: 18),
              label: const Text('Copy'),
              onPressed: () {
                Clipboard.setData(ClipboardData(text: _controller.text));
                ScaffoldMessenger.of(context)
                    .showSnackBar(const SnackBar(content: Text('Copied')));
              },
            ),
          ),
        ),
        Expanded(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(
              AppSpace.lg,
              AppSpace.sm,
              AppSpace.lg,
              AppSpace.lg,
            ),
            child: TextField(
              controller: _controller,
              maxLines: null,
              expands: true,
              textAlignVertical: TextAlignVertical.top,
              style: theme.textTheme.bodySmall?.copyWith(
                fontFamily: 'monospace',
              ),
              decoration: const InputDecoration(
                contentPadding: EdgeInsets.all(AppSpace.md),
              ),
            ),
          ),
        ),
      ],
    );
  }
}
