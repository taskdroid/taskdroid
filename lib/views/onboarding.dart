import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/services/calendar_service.dart';
import 'package:taskdroid/services/profile_storage.dart';
import 'package:taskdroid/src/rust/api.dart' hide ServerTestResult;
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_list_row.dart';
import 'package:taskdroid/widgets/common/app_pressable.dart';
import 'package:taskdroid/widgets/common/app_section_card.dart';
import 'package:taskdroid/widgets/server_test_result.dart';
import 'package:uuid/uuid.dart';

class OnboardingPage extends StatefulWidget {
  final VoidCallback onComplete;

  const OnboardingPage({super.key, required this.onComplete});

  @override
  State<OnboardingPage> createState() => _OnboardingPageState();
}

class _OnboardingPageState extends State<OnboardingPage> {
  final _pageController = PageController();
  final _syncFormKey = GlobalKey<FormState>();
  int _currentStep = 0;
  static const _totalSteps = 5;

  // 1 - name
  final _nameController = TextEditingController();
  final _nameFormKey = GlobalKey<FormState>();

  // 2 - welcome

  // 4 - calendar
  bool _calendarSync = false;
  bool _requestingCalendar = false;

  // 5 - sync
  final _serverUrlController = TextEditingController();
  final _uuidController = TextEditingController();
  final _secretController = TextEditingController();
  bool _testingServer = false;
  bool _serverTestSuccess = false;
  String? _serverTestResult;

  @override
  void dispose() {
    _pageController.dispose();
    _nameController.dispose();
    _serverUrlController.dispose();
    _uuidController.dispose();
    _secretController.dispose();
    super.dispose();
  }

  void _goToPage(int page) {
    final duration = AppMotion.of(context, AppMotion.slow);
    if (duration == Duration.zero) {
      _pageController.jumpToPage(page);
    } else {
      _pageController.animateToPage(
        page,
        duration: duration,
        curve: AppMotion.standard,
      );
    }
  }

  void _nextPage() {
    if (_currentStep == 0) {
      if (_nameFormKey.currentState?.validate() != true) return;
    }
    if (_currentStep < _totalSteps - 1) {
      _goToPage(_currentStep + 1);
    }
  }

  void _prevPage() {
    if (_currentStep > 0) {
      _goToPage(_currentStep - 1);
    }
  }

  bool _isCreating = false;

  Future<void> _createProfile({required bool skipSync}) async {
    if (_isCreating) return;

    final name = _nameController.text.trim();
    if (name.isEmpty) {
      _goToPage(0);
      return;
    }

    if (!skipSync && _syncFormKey.currentState != null) {
      if (!_syncFormKey.currentState!.validate()) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Please fix the validation errors above'),
          ),
        );
        return;
      }
    }

    setState(() => _isCreating = true);

    final profile = Profile(
      id: const Uuid().v4(),
      name: name,
      uuid: skipSync ? '' : _uuidController.text.trim(),
      secret: skipSync ? '' : _secretController.text,
      serverUrl: skipSync ? '' : _serverUrlController.text.trim(),
      calendarSync: _calendarSync,
    );

    final profileState = context.read<ProfileState>();
    try {
      await profileState.addProfile(profile);
      await profileState.setCurrentProfile(profile.id);
      if (mounted) {
        widget.onComplete();
      }
    } catch (e) {
      if (!mounted) return;
      setState(() => _isCreating = false);
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('Failed to create profile: $e')),
      );
    }
  }

  Future<void> _finish() async => _createProfile(skipSync: false);
  Future<void> _skipAndFinish() async => _createProfile(skipSync: true);

  Future<void> _testServer() async {
    final url = _serverUrlController.text.trim();
    if (url.isEmpty) {
      setState(() {
        _serverTestSuccess = false;
        _serverTestResult = 'Please enter a server URL';
      });
      return;
    }

    setState(() {
      _testingServer = true;
      _serverTestSuccess = false;
      _serverTestResult = null;
    });

    try {
      final result = await testServer(url: url);
      if (!mounted) return;
      setState(() {
        _serverTestSuccess = result.success;
        _serverTestResult = result.message;
        _testingServer = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _serverTestSuccess = false;
        _serverTestResult = 'Error: Connection failed: $e';
        _testingServer = false;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Column(
      children: [
        const SizedBox(height: AppSpace.xl),
        Expanded(
          child: PageView(
            controller: _pageController,
            physics: const NeverScrollableScrollPhysics(),
            onPageChanged: (index) => setState(() => _currentStep = index),
            children: [
              _buildNameStep(),
              _buildWelcomeStep(theme),
              _buildThemeStep(theme),
              _buildCalendarStep(),
              _buildSyncStep(),
            ],
          ),
        ),
        _buildBottomBar(theme),
      ],
    );
  }

  Widget _buildNameStep() {
    return _Step(
      icon: Icons.person_outline,
      title: 'What should we call you?',
      subtitle: 'This will be the name for your local profile. You can add more profiles later.',
      dismissKeyboardOnDrag: true,
      child: Form(
        key: _nameFormKey,
        child: TextFormField(
          controller: _nameController,
          autofocus: true,
          textInputAction: TextInputAction.next,
          onFieldSubmitted: (_) => _nextPage(),
          decoration: const InputDecoration(
            labelText: 'Profile Name',
            hintText: 'e.g., Work, Personal',
            prefixIcon: Icon(Icons.badge_outlined),
          ),
          validator: (value) {
            if (value == null || value.trim().isEmpty) {
              return 'Please enter a profile name';
            }
            final trimmed = value.trim();
            final profiles = context.read<ProfileState>().profiles;
            if (profileNameCollides(trimmed, profiles)) {
              return 'A profile with this name already exists';
            }
            return null;
          },
        ),
      ),
    );
  }

  Widget _buildWelcomeStep(ThemeData theme) {
    return _Step(
      icon: Icons.task_alt,
      title: 'Welcome to Taskdroid',
      subtitle:
          'A powerful, offline-first task manager powered by TaskChampion.',
      child: Column(
        children: [
          _buildFeatureItem(
            theme,
            Icons.format_list_bulleted,
            'Task Management',
            'Organize tasks with projects, tags, priorities, and due dates.',
          ),
          _buildFeatureItem(
            theme,
            Icons.sync,
            'Sync Across Devices',
            'Connect to a TaskChampion sync server to keep tasks in sync.',
          ),
          _buildFeatureItem(
            theme,
            Icons.calendar_today,
            'Calendar Integration',
            'Mirror tasks with due dates to your system calendar automatically.',
          ),
          _buildFeatureItem(
            theme,
            Icons.speed,
            'Smart Priorities',
            'Automatic urgency scoring helps you focus on what matters most.',
          ),
          _buildFeatureItem(
            theme,
            Icons.filter_alt,
            'Filter Presets',
            'Save and quickly switch between custom task filters.',
            last: true,
          ),
        ],
      ),
    );
  }

  Widget _buildFeatureItem(
    ThemeData theme,
    IconData icon,
    String title,
    String description, {
    bool last = false,
  }) {
    return Padding(
      padding: EdgeInsets.only(bottom: last ? 0 : AppSpace.lg),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox.square(
            dimension: 40,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: theme.colorScheme.secondaryContainer,
                shape: BoxShape.circle,
              ),
              child: Icon(
                icon,
                color: theme.colorScheme.onSecondaryContainer,
                size: 20,
              ),
            ),
          ),
          const SizedBox(width: AppSpace.md),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  style: theme.textTheme.titleSmall?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: AppSpace.xs),
                Text(
                  description,
                  style: theme.textTheme.bodyMedium?.copyWith(
                    color: theme.colorScheme.onSurfaceVariant,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildThemeStep(ThemeData theme) {
    final appState = context.watch<AppState>();
    return _Step(
      icon: Icons.palette_outlined,
      title: 'Choose your theme',
      subtitle: 'Select your preferred appearance. You can always change this later in Settings.',
      child: Row(
        children: [
          Expanded(
            child: _buildThemeCard(
              theme,
              'Light',
              Icons.light_mode,
              !appState.isDarkTheme,
              () => appState.setDarkTheme(false),
            ),
          ),
          const SizedBox(width: AppSpace.lg),
          Expanded(
            child: _buildThemeCard(
              theme,
              'Dark',
              Icons.dark_mode,
              appState.isDarkTheme,
              () => appState.setDarkTheme(true),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildThemeCard(
    ThemeData theme,
    String label,
    IconData icon,
    bool selected,
    VoidCallback onTap,
  ) {
    final colorScheme = theme.colorScheme;
    final foreground = selected
        ? colorScheme.onPrimaryContainer
        : colorScheme.onSurfaceVariant;

    return AppPressable(
      onTap: onTap,
      child: AnimatedContainer(
        duration: AppMotion.of(context, AppMotion.normal),
        curve: AppMotion.standard,
        padding: const EdgeInsets.symmetric(vertical: AppSpace.xl),
        decoration: BoxDecoration(
          color: selected
              ? colorScheme.primaryContainer
              : colorScheme.surfaceContainerHigh,
          borderRadius: BorderRadius.circular(AppRadius.card),
          // Always 2 px so selecting a card does not change its size.
          border: Border.all(
            color: selected
                ? colorScheme.primary
                : colorScheme.primary.withValues(alpha: 0),
            width: 2,
          ),
        ),
        child: Column(
          children: [
            Icon(icon, size: 48, color: foreground),
            const SizedBox(height: AppSpace.lg),
            Text(
              label,
              style: theme.textTheme.titleMedium?.copyWith(
                fontWeight: selected ? FontWeight.bold : FontWeight.w500,
                color: foreground,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildCalendarStep() {
    return _Step(
      icon: Icons.calendar_month,
      title: 'Calendar Sync',
      subtitle: 'Allow Taskdroid to automatically mirror tasks with due dates directly to your device calendar.',
      child: AppSectionCard(
        child: AppListRow.toggle(
          title: 'Enable Calendar Sync',
          subtitle: _requestingCalendar
              ? 'Requesting permission...'
              : _calendarSync
              ? 'Calendar sync is active'
              : 'Tap to grant permissions',
          value: _calendarSync,
          onChanged: _requestingCalendar
              ? null
              : (value) async {
                  if (value) {
                    setState(() => _requestingCalendar = true);
                    bool hasPermission = false;
                    Object? error;
                    try {
                      final service = CalendarService();
                      hasPermission = await service.requestPermissions();
                    } catch (e) {
                      error = e;
                    } finally {
                      if (mounted) {
                        setState(() {
                          _requestingCalendar = false;
                          _calendarSync = hasPermission;
                        });
                      }
                    }
                    if (!mounted) return;
                    if (error != null) {
                      ScaffoldMessenger.of(context).showSnackBar(
                        SnackBar(
                          content: Text('Calendar permission failed: $error'),
                        ),
                      );
                    } else if (!hasPermission) {
                      ScaffoldMessenger.of(context).showSnackBar(
                        const SnackBar(
                          content: Text(
                            'Calendar permission denied. You can enable it later.',
                          ),
                        ),
                      );
                    }
                  } else {
                    setState(() => _calendarSync = false);
                  }
                },
        ),
      ),
    );
  }

  Widget _buildSyncStep() {
    return _Step(
      icon: Icons.cloud_sync_outlined,
      title: 'Sync Server',
      subtitle: 'Connect to a TaskChampion sync server to backup and share tasks. You can skip this and set it up later.',
      dismissKeyboardOnDrag: true,
      child: Form(
        key: _syncFormKey,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            TextFormField(
              controller: _serverUrlController,
              decoration: const InputDecoration(
                labelText: 'Server URL',
                hintText: 'https://sync.example.com',
                prefixIcon: Icon(Icons.dns_outlined),
              ),
              keyboardType: TextInputType.url,
            ),
            const SizedBox(height: AppSpace.md),
            TextFormField(
              controller: _uuidController,
              decoration: const InputDecoration(
                labelText: 'Client UUID',
                prefixIcon: Icon(Icons.fingerprint),
                hintText: '123e4567-e89b-12d3-a456-426614174000',
              ),
              validator: (value) {
                final trimmed = value?.trim() ?? '';
                if (trimmed.isNotEmpty) {
                  final uuidRegex = RegExp(
                    r'^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$',
                    caseSensitive: false,
                  );
                  if (!uuidRegex.hasMatch(trimmed)) {
                    return 'Enter a valid UUID';
                  }
                }
                return null;
              },
            ),
            const SizedBox(height: AppSpace.md),
            TextFormField(
              controller: _secretController,
              decoration: const InputDecoration(
                labelText: 'Encryption Secret',
                prefixIcon: Icon(Icons.key_outlined),
              ),
              obscureText: true,
            ),
            const SizedBox(height: AppSpace.lg),
            OutlinedButton.icon(
              onPressed: _testingServer ? null : _testServer,
              icon: _testingServer
                  ? const SizedBox(
                      width: 20,
                      height: 20,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Icon(Icons.network_check),
              label: Text(
                _testingServer
                    ? 'Testing Connection...'
                    : 'Test Server Connection',
              ),
              style: OutlinedButton.styleFrom(
                shape: const StadiumBorder(),
                minimumSize: const Size.fromHeight(AppRow.single),
              ),
            ),
            if (_serverTestResult != null) ...[
              const SizedBox(height: AppSpace.md),
              ServerTestResult(
                message: _serverTestResult!,
                success: _serverTestSuccess,
              ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _buildBottomBar(ThemeData theme) {
    final isLastStep = _currentStep == _totalSteps - 1;
    final pillStyle = FilledButton.styleFrom(shape: const StadiumBorder());

    return Padding(
      padding: const EdgeInsets.fromLTRB(
        AppSpace.xl,
        AppSpace.lg,
        AppSpace.xl,
        AppSpace.xl,
      ),
      child: Row(
        children: [
          // Kept in the layout on step 1 so the dots stay put.
          Visibility(
            visible: _currentStep > 0,
            maintainSize: true,
            maintainAnimation: true,
            maintainState: true,
            child: TextButton(
              onPressed: _isCreating ? null : _prevPage,
              child: const Text('Back'),
            ),
          ),

          const Spacer(),

          // dots progress
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (var index = 0; index < _totalSteps; index++) ...[
                if (index > 0) const SizedBox(width: AppSpace.xs),
                AnimatedContainer(
                  duration: AppMotion.of(context, AppMotion.slow),
                  curve: AppMotion.standard,
                  width: index == _currentStep ? 24 : 8,
                  height: 8,
                  decoration: ShapeDecoration(
                    shape: const StadiumBorder(),
                    color: index == _currentStep
                        ? theme.colorScheme.primary
                        : theme.colorScheme.primaryContainer,
                  ),
                ),
              ],
            ],
          ),

          const Spacer(),

          if (isLastStep) ...[
            TextButton(
              onPressed: _isCreating ? null : _skipAndFinish,
              style: TextButton.styleFrom(
                foregroundColor: theme.colorScheme.onSurfaceVariant,
              ),
              child: const Text('Skip'),
            ),
            const SizedBox(width: AppSpace.sm),
            FilledButton(
              onPressed: _isCreating ? null : _finish,
              style: pillStyle,
              child: _isCreating
                  ? const SizedBox(
                      width: 20,
                      height: 20,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Text('Finish'),
            ),
          ] else
            FilledButton(
              onPressed: _isCreating ? null : _nextPage,
              style: pillStyle,
              child: const Text('Next'),
            ),
        ],
      ),
    );
  }
}

/// One onboarding step: a hero icon, a title, a subtitle and the step's own
/// content, centred and scrollable.
class _Step extends StatelessWidget {
  const _Step({
    required this.icon,
    required this.title,
    required this.subtitle,
    this.child,
    this.dismissKeyboardOnDrag = false,
  });

  final IconData icon;
  final String title;
  final String subtitle;
  final Widget? child;
  final bool dismissKeyboardOnDrag;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    return Center(
      child: SingleChildScrollView(
        keyboardDismissBehavior: dismissKeyboardOnDrag
            ? ScrollViewKeyboardDismissBehavior.onDrag
            : ScrollViewKeyboardDismissBehavior.manual,
        padding: const EdgeInsets.symmetric(horizontal: AppSpace.xl),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            DecoratedBox(
              decoration: BoxDecoration(
                color: colorScheme.primaryContainer,
                shape: BoxShape.circle,
              ),
              child: Padding(
                padding: const EdgeInsets.all(AppSpace.xl),
                child: Icon(
                  icon,
                  size: 64,
                  color: colorScheme.onPrimaryContainer,
                ),
              ),
            ),
            const SizedBox(height: AppSpace.xl),
            Text(
              title,
              style: theme.textTheme.headlineMedium?.copyWith(
                fontWeight: FontWeight.bold,
              ),
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: AppSpace.md),
            Text(
              subtitle,
              style: theme.textTheme.bodyLarge?.copyWith(
                color: colorScheme.onSurfaceVariant,
              ),
              textAlign: TextAlign.center,
            ),
            if (child != null) ...[
              const SizedBox(height: AppSpace.xl * 2),
              child!,
            ],
          ],
        ),
      ),
    );
  }
}
