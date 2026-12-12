import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/version.dart';
import 'package:taskdroid/widgets/common/app_pressable.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

class AppDrawer extends StatelessWidget {
  const AppDrawer({super.key, required this.currentRoute});

  final String currentRoute;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    return Drawer(
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.horizontal(
          right: Radius.circular(AppRadius.sheet),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _buildHeader(context, colorScheme, theme),
          const SizedBox(height: AppSpace.md),
          Expanded(
            child: SingleChildScrollView(
              padding: const EdgeInsets.symmetric(horizontal: AppSpace.md),
              child: Column(
                children: [
                  _NavButton(
                    icon: Icons.home_outlined,
                    activeIcon: Icons.home,
                    label: 'Home',
                    isSelected: currentRoute == '/',
                    onTap: () => _navigate(context, '/'),
                  ),
                  const SizedBox(height: AppSpace.xs),
                  _NavButton(
                    icon: Icons.badge_outlined,
                    activeIcon: Icons.badge,
                    label: 'Profiles & Sync',
                    isSelected: currentRoute == '/credentials',
                    onTap: () => _navigate(context, '/credentials'),
                  ),
                  const SizedBox(height: AppSpace.xs),
                  _NavButton(
                    icon: Icons.swap_vert_circle_outlined,
                    activeIcon: Icons.swap_vert_circle,
                    label: 'Data Management',
                    isSelected: currentRoute == '/data',
                    onTap: () => _navigate(context, '/data'),
                  ),
                  const SizedBox(height: AppSpace.xl),
                  _NavButton(
                    icon: Icons.settings_outlined,
                    activeIcon: Icons.settings,
                    label: 'Settings',
                    isSelected: currentRoute == '/settings',
                    onTap: () => _navigate(context, '/settings'),
                  ),
                ],
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.all(AppSpace.xl),
            child: Text(
              'Taskdroid ${_getVersion()}',
              style: theme.textTheme.labelSmall?.copyWith(
                color: colorScheme.onSurfaceVariant.withValues(alpha: 0.5),
                letterSpacing: 0.5,
              ),
            ),
          ),
        ],
      ),
    );
  }

  String _getVersion() {
    final base = AppVersion.version.split('+').first;
    return kDebugMode ? '$base (debug)' : base;
  }

  Widget _buildHeader(
    BuildContext context,
    ColorScheme colorScheme,
    ThemeData theme,
  ) {
    return Consumer<ProfileState>(
      builder: (context, profileState, _) {
        final currentProfile = profileState.currentProfile;
        final initials = (currentProfile?.name.isNotEmpty ?? false)
            ? currentProfile!.name[0].toUpperCase()
            : 'T';

        // Get safe area padding for status bar
        final topPadding = MediaQuery.of(context).padding.top;

        return Container(
          width: double.infinity,
          padding: EdgeInsets.fromLTRB(
            AppSpace.xl,
            topPadding + AppSpace.xl,
            AppSpace.xl,
            AppSpace.xl,
          ),
          decoration: BoxDecoration(
            color: colorScheme.surfaceContainerLow,
            borderRadius: const BorderRadius.only(
              bottomRight: Radius.circular(AppRadius.sheet),
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              CircleAvatar(
                radius: 28,
                backgroundColor: colorScheme.primaryContainer,
                foregroundColor: colorScheme.onPrimaryContainer,
                child: Text(
                  initials,
                  style: theme.textTheme.titleLarge?.copyWith(
                    fontWeight: FontWeight.w600,
                    color: colorScheme.onPrimaryContainer,
                  ),
                ),
              ),
              const SizedBox(height: AppSpace.lg),
              AppPressable(
                onTap: () => _showProfileSelector(context, profileState),
                child: DecoratedBox(
                  decoration: ShapeDecoration(
                    shape: const StadiumBorder(),
                    color: colorScheme.surfaceContainerHighest,
                  ),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: AppSpace.md,
                      vertical: AppSpace.sm,
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Flexible(
                          child: Text(
                            currentProfile?.name ?? 'Select Profile',
                            style: theme.textTheme.titleMedium?.copyWith(
                              fontWeight: FontWeight.w600,
                            ),
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                        const SizedBox(width: AppSpace.sm),
                        Icon(
                          Icons.unfold_more_rounded,
                          size: 18,
                          color: colorScheme.onSurfaceVariant,
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ),
        );
      },
    );
  }

  void _navigate(BuildContext context, String route) {
    final navigator = Navigator.of(context);
    navigator.pop();

    if (currentRoute == route) return;

    if (route == '/') {
      navigator.pushNamedAndRemoveUntil('/', (route) => false);
    } else {
      navigator.pushNamed(route);
    }
  }

  Future<void> _showProfileSelector(
    BuildContext context,
    ProfileState state,
  ) async {
    final colorScheme = Theme.of(context).colorScheme;
    final profiles = state.profiles;

    if (profiles.isEmpty) {
      final navigator = Navigator.of(context);
      navigator.pop(); // close drawer
      navigator.pushNamed('/credentials');
      return;
    }

    final profileId = await showAppSheet<String>(
      context,
      builder: (context) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const AppSheetHeader(title: 'Switch Profile'),
          Flexible(
            child: SingleChildScrollView(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: profiles.map((profile) {
                  final isCurrent = profile.id == state.currentProfileId;
                  final initial = profile.name.isNotEmpty
                      ? profile.name[0].toUpperCase()
                      : 'T';
                  return ListTile(
                    leading: CircleAvatar(
                      backgroundColor: isCurrent
                          ? colorScheme.primary
                          : colorScheme.surfaceContainerHighest,
                      foregroundColor: isCurrent
                          ? colorScheme.onPrimary
                          : colorScheme.onSurfaceVariant,
                      child: Text(initial),
                    ),
                    title: Text(
                      profile.name,
                      style: TextStyle(
                        fontWeight: isCurrent
                            ? FontWeight.bold
                            : FontWeight.normal,
                      ),
                    ),
                    trailing: isCurrent
                        ? Icon(Icons.check_circle, color: colorScheme.primary)
                        : null,
                    onTap: () => Navigator.pop(context, profile.id),
                  );
                }).toList(),
              ),
            ),
          ),
          const SizedBox(height: AppSpace.lg),
        ],
      ),
    );

    if (profileId == null || !context.mounted) return;

    try {
      await state.setCurrentProfile(profileId);
      HapticFeedback.selectionClick();
    } catch (e) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('Failed to switch profile: $e'),
          backgroundColor: colorScheme.error,
          behavior: SnackBarBehavior.floating,
        ),
      );
    }
  }
}

class _NavButton extends StatelessWidget {
  final IconData icon;
  final IconData activeIcon;
  final String label;
  final bool isSelected;
  final VoidCallback onTap;

  const _NavButton({
    required this.icon,
    required this.activeIcon,
    required this.label,
    required this.isSelected,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final foreground = isSelected
        ? colorScheme.onSecondaryContainer
        : colorScheme.onSurfaceVariant;

    return AppPressable(
      onTap: onTap,
      child: DecoratedBox(
        decoration: ShapeDecoration(
          shape: const StadiumBorder(),
          color: isSelected
              ? colorScheme.secondaryContainer
              : Colors.transparent,
        ),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: AppRow.single),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
            child: Row(
              children: [
                Icon(
                  isSelected ? activeIcon : icon,
                  size: 24,
                  color: foreground,
                ),
                const SizedBox(width: AppSpace.md),
                Expanded(
                  child: Text(
                    label,
                    style: theme.textTheme.labelLarge?.copyWith(
                      fontWeight: isSelected ? FontWeight.w600 : null,
                      color: foreground,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
