import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/theme/tokens.dart';

/// A title/subtitle row meant to be stacked inside an `AppSectionCard`.
///
/// The two-line counterpart of `AppValueRow`: a title, an optional muted
/// subtitle and an optional trailing widget. [AppListRow.toggle] ends in a
/// [Switch] and toggles it when any part of the row is tapped.
class AppListRow extends StatelessWidget {
  const AppListRow({
    super.key,
    required this.title,
    this.subtitle,
    this.icon,
    this.trailing,
    this.onTap,
    this.enabled = true,
    this.subtitleMaxLines = 2,
  }) : _toggleValue = null,
       _onToggle = null;

  /// A row ending in a [Switch]. The row and the switch both call
  /// [onChanged]; a `null` [onChanged] disables the row.
  const AppListRow.toggle({
    super.key,
    required this.title,
    this.subtitle,
    this.icon,
    required bool value,
    required ValueChanged<bool>? onChanged,
  }) : _toggleValue = value,
       _onToggle = onChanged,
       trailing = null,
       onTap = null,
       enabled = onChanged != null,
       subtitleMaxLines = 2;

  final String title;
  final String? subtitle;
  final IconData? icon;
  final Widget? trailing;
  final VoidCallback? onTap;
  final bool enabled;
  final int subtitleMaxLines;

  final bool? _toggleValue;
  final ValueChanged<bool>? _onToggle;

  bool get _isToggle => _toggleValue != null;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    // Material's disabled-content opacity.
    final disabledColor = colorScheme.onSurface.withValues(alpha: 0.38);

    final VoidCallback? handleTap;
    final Widget? trailingWidget;
    if (_isToggle) {
      final onToggle = _onToggle;
      final value = _toggleValue!;
      handleTap = onToggle == null ? null : () => onToggle(!value);
      trailingWidget = Switch(value: value, onChanged: onToggle);
    } else {
      handleTap = enabled ? onTap : null;
      trailingWidget = trailing;
    }

    final hasSubtitle = subtitle != null && subtitle!.isNotEmpty;

    return InkWell(
      onTap: handleTap,
      child: ConstrainedBox(
        constraints: BoxConstraints(
          minHeight: hasSubtitle ? AppRow.twoLine : AppRow.single,
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(
            horizontal: AppSpace.lg,
            vertical: AppSpace.md,
          ),
          child: Row(
            children: [
              if (icon != null) ...[
                Icon(
                  icon,
                  size: 20,
                  color: enabled ? colorScheme.onSurfaceVariant : disabledColor,
                ),
                const SizedBox(width: AppSpace.md),
              ],
              Expanded(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      title,
                      style: theme.textTheme.bodyLarge?.copyWith(
                        color: enabled ? null : disabledColor,
                      ),
                    ),
                    if (hasSubtitle)
                      Text(
                        subtitle!,
                        maxLines: subtitleMaxLines,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: enabled
                              ? colorScheme.onSurfaceVariant
                              : disabledColor,
                        ),
                      ),
                  ],
                ),
              ),
              if (trailingWidget != null) ...[
                const SizedBox(width: AppSpace.md),
                trailingWidget,
              ],
            ],
          ),
        ),
      ),
    );
  }
}
