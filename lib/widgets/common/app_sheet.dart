import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/theme/tokens.dart';

/// Dismisses the keyboard when a tap lands on space no other widget claims.
///
/// Install this once, around the whole app (in `MaterialApp.builder`), so it
/// covers routes and the Navigator overlay, sheets included. Buttons, list
/// tiles and fields win the gesture arena; only unclaimed taps reach this.
/// `onTap` (not a pointer listener) so tapping another field does not blink the
/// keyboard. Sheets must not add a layer of their own.
class AppTapToDismiss extends StatelessWidget {
  const AppTapToDismiss({super.key, this.child});

  final Widget? child;

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      behavior: HitTestBehavior.translucent,
      onTap: () => FocusManager.instance.primaryFocus?.unfocus(),
      child: child,
    );
  }
}

/// The only way to open a bottom sheet in this app. Shape, drag handle,
/// clipping, safe area and keyboard avoidance come from the theme and this
/// helper; call sites supply content only.
Future<T?> showAppSheet<T>(
  BuildContext context, {
  required WidgetBuilder builder,
  bool scrollControlled = false,
  double? heightFactor,
}) {
  return showModalBottomSheet<T>(
    context: context,
    isScrollControlled: scrollControlled,
    useSafeArea: true,
    builder: (sheetContext) {
      Widget content = SafeArea(top: false, child: builder(sheetContext));

      if (heightFactor != null) {
        content = FractionallySizedBox(
          heightFactor: heightFactor,
          child: content,
        );
      }

      // `showModalBottomSheet` anchors the sheet to the bottom of the screen and
      // ignores `viewInsets`, so lift it ourselves. Done outside the
      // `FractionallySizedBox` so a fractional sheet is a fraction of the space
      // the keyboard leaves over.
      return AnimatedPadding(
        padding: EdgeInsets.only(
          bottom: MediaQuery.viewInsetsOf(sheetContext).bottom,
        ),
        duration: AppMotion.of(sheetContext, AppMotion.normal),
        curve: AppMotion.standard,
        // A field focused while the keyboard opens asks to be scrolled into
        // view before this lift has run, so it can end up behind the
        // keyboard. Once the sheet has settled, bring the focused field back
        // into view.
        onEnd: _revealFocusedField,
        child: content,
      );
    },
  );
}

void _revealFocusedField() {
  final focusedContext = FocusManager.instance.primaryFocus?.context;
  if (focusedContext == null || !focusedContext.mounted) return;
  if (Scrollable.maybeOf(focusedContext) == null) return;
  Scrollable.ensureVisible(
    focusedContext,
    duration: AppMotion.of(focusedContext, AppMotion.fast),
    curve: AppMotion.standard,
    alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
  );
}

/// Action bar for form sheets: Cancel on the left, title centred, primary
/// action on the right. Replaces [AppSheetHeader] when the sheet has a confirm
/// action; list and menu sheets keep [AppSheetHeader].
class AppSheetActionBar extends StatelessWidget {
  const AppSheetActionBar({
    super.key,
    required this.title,
    required this.onCancel,
    required this.actionLabel,
    this.onAction,
    this.cancelLabel = 'Cancel',
  });

  final String title;
  final VoidCallback onCancel;
  final String actionLabel;

  /// `null` renders the action disabled.
  final VoidCallback? onAction;
  final String cancelLabel;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        AppSpace.lg,
        0,
        AppSpace.lg,
        AppSpace.sm,
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 48),
        child: Row(
          children: [
            TextButton(
              style: TextButton.styleFrom(
                padding: const EdgeInsets.symmetric(horizontal: AppSpace.sm),
              ),
              onPressed: onCancel,
              child: Text(cancelLabel),
            ),
            // Fixed gutters so a title that fills the middle never sits flush
            // against either button on a narrow sheet.
            const SizedBox(width: AppSpace.sm),
            Expanded(
              child: Text(
                title,
                textAlign: TextAlign.center,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: theme.textTheme.titleLarge?.copyWith(
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
            const SizedBox(width: AppSpace.sm),
            FilledButton(
              style: FilledButton.styleFrom(
                padding: const EdgeInsets.symmetric(horizontal: AppSpace.md),
              ),
              onPressed: onAction,
              child: Text(actionLabel),
            ),
          ],
        ),
      ),
    );
  }
}

/// Title row at the top of a sheet, under the theme's drag handle.
class AppSheetHeader extends StatelessWidget {
  const AppSheetHeader({
    super.key,
    required this.title,
    this.subtitle,
    this.trailing,
  });

  final String title;
  final String? subtitle;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        AppSpace.lg,
        0,
        AppSpace.lg,
        AppSpace.sm,
      ),
      child: Row(
        children: [
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  style: theme.textTheme.titleLarge?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
                if (subtitle != null) ...[
                  const SizedBox(height: AppSpace.xs),
                  Text(
                    subtitle!,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ],
            ),
          ),
          ?trailing,
        ],
      ),
    );
  }
}

/// Borderless, unfilled and unpadded: for a sheet's main text field, where
/// the sheet itself is the field.
const appBorderlessInputDecoration = InputDecoration(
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

/// The trimmed [text], or `null` when it is blank: a [AppTextInputSheet.parse]
/// for sheets that need some text.
String? nonBlankText(String text) {
  final trimmed = text.trim();
  return trimmed.isEmpty ? null : trimmed;
}

/// A form sheet with one large borderless text field.
///
/// Pops with what [parse] returns for the text, or `null` on cancel. While
/// [parse] returns `null` the action stays disabled.
class AppTextInputSheet<T extends Object> extends StatefulWidget {
  const AppTextInputSheet({
    super.key,
    required this.title,
    required this.parse,
    this.actionLabel = 'Save',
    this.initialText = '',
    this.selectAll = false,
    this.caption,
    this.hintText,
    this.helperText,
    this.keyboardType,
    this.textCapitalization = TextCapitalization.none,
    this.lines = 1,
  });

  final String title;
  final T? Function(String text) parse;
  final String actionLabel;
  final String initialText;

  /// Selects [initialText] so typing replaces it.
  final bool selectAll;

  /// Small monospace text above the field, such as the key being edited.
  final String? caption;
  final String? hintText;
  final String? helperText;
  final TextInputType? keyboardType;
  final TextCapitalization textCapitalization;
  final int lines;

  @override
  State<AppTextInputSheet<T>> createState() => _AppTextInputSheetState<T>();
}

class _AppTextInputSheetState<T extends Object>
    extends State<AppTextInputSheet<T>> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.initialText,
  );

  @override
  void initState() {
    super.initState();
    if (widget.selectAll) {
      _controller.selection = TextSelection(
        baseOffset: 0,
        extentOffset: _controller.text.length,
      );
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _submit(String text) {
    final value = widget.parse(text);
    if (value != null) Navigator.pop(context, value);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final caption = widget.caption;

    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ValueListenableBuilder<TextEditingValue>(
          valueListenable: _controller,
          builder: (context, value, _) => AppSheetActionBar(
            title: widget.title,
            onCancel: () => Navigator.pop(context),
            actionLabel: widget.actionLabel,
            onAction: widget.parse(value.text) == null
                ? null
                : () => _submit(value.text),
          ),
        ),
        Flexible(
          child: SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(
              AppSpace.lg,
              AppSpace.md,
              AppSpace.lg,
              AppSpace.xl,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (caption != null) ...[
                  Text(
                    caption,
                    style: theme.textTheme.bodySmall?.copyWith(
                      fontFamily: 'monospace',
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: AppSpace.md),
                ],
                TextField(
                  controller: _controller,
                  autofocus: true,
                  minLines: widget.lines,
                  maxLines: widget.lines,
                  keyboardType: widget.keyboardType,
                  textCapitalization: widget.textCapitalization,
                  textInputAction: widget.lines == 1
                      ? TextInputAction.done
                      : null,
                  onSubmitted: widget.lines == 1 ? _submit : null,
                  style: theme.textTheme.titleLarge,
                  decoration: appBorderlessInputDecoration.copyWith(
                    hintText: widget.hintText,
                    helperText: widget.helperText,
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

/// One row of [showAppOptionSheet].
class AppSheetOption<T> {
  const AppSheetOption({
    required this.value,
    required this.title,
    this.subtitle,
    this.icon,
    this.selected = false,
    this.destructive = false,
    this.enabled = true,
  });

  final T value;
  final String title;
  final String? subtitle;
  final IconData? icon;

  /// Marks the current choice with a check.
  final bool selected;

  /// Tints the icon and title with the error colour.
  final bool destructive;
  final bool enabled;
}

/// A titled sheet listing [options]; pops with the tapped option's value, or
/// `null` when dismissed. Scrolls when the list outgrows the sheet.
Future<T?> showAppOptionSheet<T>(
  BuildContext context, {
  required String title,
  required List<AppSheetOption<T>> options,
}) {
  return showAppSheet<T>(
    context,
    builder: (context) {
      final error = Theme.of(context).colorScheme.error;
      return ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.only(bottom: AppSpace.lg),
        children: [
          AppSheetHeader(title: title),
          for (final option in options)
            ListTile(
              enabled: option.enabled,
              iconColor: option.destructive ? error : null,
              textColor: option.destructive ? error : null,
              leading: option.icon == null ? null : Icon(option.icon),
              title: Text(option.title),
              subtitle: option.subtitle == null
                  ? null
                  : Text(
                      option.subtitle!,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
              trailing: option.selected ? const Icon(Icons.check) : null,
              onTap: () => Navigator.pop(context, option.value),
            ),
        ],
      );
    },
  );
}
