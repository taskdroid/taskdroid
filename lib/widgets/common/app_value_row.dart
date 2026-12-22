import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/theme/tokens.dart';

/// A label/value row meant to be stacked inside an `AppSectionCard`.
///
/// Without a [value] the row shows [placeholder] in a muted colour; with one it
/// shows the value and, when [onClear] is given, a clear button. A tappable row
/// ([onTap] set) ends in a chevron; a read-only row ends at its value.
class AppValueRow extends StatelessWidget {
  const AppValueRow({
    super.key,
    required this.label,
    this.icon,
    this.value,
    this.placeholder = 'Not set',
    this.onTap,
    this.onClear,
    this.trailing,
    this.leading,
    this.valueColor,
    this.padding = const EdgeInsets.symmetric(horizontal: AppSpace.lg),
  });

  final IconData? icon;
  final String label;
  final String? value;
  final String placeholder;
  final VoidCallback? onTap;
  final VoidCallback? onClear;
  final Widget? trailing;

  /// Replaces [icon] when the row needs a non-icon leading mark.
  final Widget? leading;

  /// Tints the value text; defaults to the label colour.
  final Color? valueColor;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final hasValue = value != null && value!.isNotEmpty;

    return InkWell(
      onTap: onTap,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: AppRow.single),
        child: Padding(
          padding: padding,
          // The value keeps its natural width (capped at 60% of the row) and
          // the label takes everything else, so a short value never squeezes
          // a long label, and a long value (a full date, a task description)
          // only truncates when it really doesn't fit.
          child: LayoutBuilder(
            builder: (context, constraints) => Row(
              children: [
                if (leading != null) ...[
                  leading!,
                  const SizedBox(width: AppSpace.md),
                ] else if (icon != null) ...[
                  Icon(icon, size: 20, color: colorScheme.onSurfaceVariant),
                  const SizedBox(width: AppSpace.md),
                ],
                Expanded(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodyLarge,
                  ),
                ),
                // A row with a custom trailing widget and no value is a plain
                // labelled row, so it shows no placeholder.
                if (hasValue || trailing == null) ...[
                  const SizedBox(width: AppSpace.md),
                  ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: constraints.maxWidth * 0.6,
                    ),
                    child: Text(
                      hasValue ? value! : placeholder,
                      textAlign: TextAlign.right,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.bodyLarge?.copyWith(
                        color: hasValue
                            ? valueColor
                            : colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ),
                ],
                if (trailing != null)
                  trailing!
                else if (hasValue && onClear != null)
                  IconButton(
                    onPressed: onClear,
                    icon: const Icon(Icons.close, size: 18),
                    tooltip: 'Clear',
                    visualDensity: VisualDensity.compact,
                    constraints: const BoxConstraints(),
                    padding: const EdgeInsets.all(AppSpace.xs),
                  )
                else if (onTap != null)
                  Icon(
                    Icons.chevron_right,
                    size: 20,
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
