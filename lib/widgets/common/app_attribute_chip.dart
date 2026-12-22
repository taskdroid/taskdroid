import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_pressable.dart';

/// A compact, chip-shaped attribute editor: [icon] + [label] when unset,
/// [icon] + [value] on the primary container when set, plus a clear affordance
/// when [onClear] is given.
class AppAttributeChip extends StatelessWidget {
  const AppAttributeChip({
    super.key,
    required this.icon,
    required this.label,
    required this.onTap,
    this.value,
    this.onClear,
    this.expand = false,
    this.maxLines = 1,
  });

  final IconData icon;
  final String label;
  final String? value;
  final VoidCallback onTap;
  final VoidCallback? onClear;

  /// When true the chip fills the width it is given, with the text taking the
  /// slack, instead of hugging its content.
  final bool expand;

  /// How many lines the label or value may use before ellipsizing.
  final int maxLines;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final isSet = value != null && value!.isNotEmpty;
    final foreground = isSet
        ? colorScheme.onPrimaryContainer
        : colorScheme.onSurfaceVariant;

    final text = Text(
      isSet ? value! : label,
      maxLines: maxLines,
      overflow: TextOverflow.ellipsis,
      style: theme.textTheme.labelLarge?.copyWith(color: foreground),
    );

    return AppPressable(
      onTap: onTap,
      child: Container(
        constraints: const BoxConstraints(minHeight: 36),
        padding: EdgeInsetsDirectional.only(
          start: AppSpace.md,
          end: isSet && onClear != null ? 0 : AppSpace.md,
          top: AppSpace.sm,
          bottom: AppSpace.sm,
        ),
        decoration: BoxDecoration(
          color: isSet ? colorScheme.primaryContainer : Colors.transparent,
          borderRadius: BorderRadius.circular(AppRadius.chip),
          border: Border.all(
            color: isSet
                ? Colors.transparent
                : colorScheme.outline.withValues(alpha: 0.3),
          ),
        ),
        child: Row(
          mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
          children: [
            Icon(icon, size: 16, color: foreground),
            const SizedBox(width: AppSpace.sm),
            if (expand) Expanded(child: text) else Flexible(child: text),
            if (isSet && onClear != null)
              GestureDetector(
                onTap: onClear,
                behavior: HitTestBehavior.opaque,
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(
                    start: AppSpace.sm,
                    end: AppSpace.md,
                  ),
                  child: Icon(Icons.close, size: 18, color: foreground),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
