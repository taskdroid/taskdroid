import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_pressable.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

class FilterTabsRow extends StatelessWidget {
  const FilterTabsRow({super.key});

  @override
  Widget build(BuildContext context) {
    final dialogContext = context;

    // rebuild when filterTabs or currentTab changes
    return Selector<TaskState, (List<FilterTab>, String?)>(
      selector: (_, state) => (state.filterTabs, state.currentTab?.id),
      builder: (context, data, _) {
        final (tabs, currentTabId) = data;

        final taskState = context.read<TaskState>();

        if (tabs.isEmpty) {
          return const SizedBox.shrink();
        }

        // A horizontal ListView needs a bounded height and cannot size itself
        // from its children, so the height is the tab's own anatomy: label
        // padding, a label line (scaled with the text), and the indicator.
        final labelLine = MediaQuery.textScalerOf(context).scale(AppSpace.xl);

        return SizedBox(
          height: AppSpace.sm + labelLine + AppSpace.xs * 2,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
            itemCount: tabs.length + 1,
            separatorBuilder: (_, _) => const SizedBox(width: AppSpace.xs),
            itemBuilder: (context, index) {
              if (index == tabs.length) {
                return _AddTabButton(
                  key: const ValueKey('add-new-tab-chip'),
                  onNewTabCreated: (name) {
                    WidgetsBinding.instance.addPostFrameCallback((_) {
                      taskState.addFilterTab(name);
                    });
                  },
                );
              }

              final tab = tabs[index];
              final isActive = tab.id == currentTabId;

              return _Tab(
                key: ValueKey(tab.id),
                tab: tab,
                isActive: isActive,
                taskState: taskState,
                dialogContext: dialogContext,
              );
            },
          ),
        );
      },
    );
  }
}

/// A text tab: the label over an indicator bar that is `primary` when active.
class _Tab extends StatelessWidget {
  const _Tab({
    super.key,
    required this.tab,
    required this.isActive,
    required this.taskState,
    required this.dialogContext,
  });

  final FilterTab tab;
  final bool isActive;
  final TaskState taskState;
  final BuildContext dialogContext;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final duration = AppMotion.of(context, AppMotion.fast);

    return AppPressable(
      onTap: () => taskState.switchToTab(tab.id),
      onLongPress: () => _showTabMenu(context),
      child: IntrinsicWidth(
        child: Column(
          mainAxisAlignment: MainAxisAlignment.end,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            // A short gap under the label keeps the indicator visibly
            // attached to its tab.
            Padding(
              padding: const EdgeInsets.fromLTRB(
                AppSpace.md,
                AppSpace.sm,
                AppSpace.md,
                AppSpace.xs,
              ),
              child: AnimatedDefaultTextStyle(
                duration: duration,
                curve: AppMotion.standard,
                style: theme.textTheme.titleSmall!.copyWith(
                  fontWeight: isActive ? FontWeight.w600 : FontWeight.w500,
                  color: isActive
                      ? colorScheme.onSurface
                      : colorScheme.onSurfaceVariant,
                ),
                child: Text(tab.name, maxLines: 1),
              ),
            ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: AppSpace.md),
              child: AnimatedContainer(
                duration: duration,
                curve: AppMotion.standard,
                height: AppSpace.xs,
                decoration: ShapeDecoration(
                  shape: const StadiumBorder(),
                  color: isActive ? colorScheme.primary : Colors.transparent,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Future<void> _showTabMenu(BuildContext context) async {
    final canDelete = taskState.filterTabs.length > 1;

    final action = await showAppSheet<_TabMenuAction>(
      context,
      builder: (context) {
        final theme = Theme.of(context);

        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const AppSheetHeader(title: 'Tab Options'),
            ListTile(
              contentPadding: const EdgeInsets.symmetric(
                horizontal: AppSpace.lg,
              ),
              leading: Icon(
                Icons.edit_outlined,
                color: theme.colorScheme.primary,
              ),
              title: const Text(
                'Rename tab',
                style: TextStyle(fontWeight: FontWeight.w500),
              ),
              onTap: () => Navigator.pop(context, _TabMenuAction.rename),
            ),
            ListTile(
              contentPadding: const EdgeInsets.symmetric(
                horizontal: AppSpace.lg,
              ),
              leading: Icon(
                Icons.delete_outline,
                color: canDelete ? theme.colorScheme.error : null,
              ),
              title: Text(
                canDelete ? 'Delete tab' : 'Cannot delete last tab',
                style: TextStyle(
                  fontWeight: FontWeight.w500,
                  color: canDelete ? theme.colorScheme.error : null,
                ),
              ),
              onTap: canDelete
                  ? () => Navigator.pop(context, _TabMenuAction.delete)
                  : null,
            ),
            const SizedBox(height: AppSpace.lg),
          ],
        );
      },
    );

    if (!dialogContext.mounted || action == null) return;

    switch (action) {
      case _TabMenuAction.rename:
        await _showRenameDialog(dialogContext);
        break;
      case _TabMenuAction.delete:
        await taskState.deleteFilterTab(tab.id);
        break;
    }
  }

  Future<void> _showRenameDialog(BuildContext context) async {
    final newName = await showAppSheet<String>(
      context,
      scrollControlled: true,
      builder: (_) => _TabNameSheet(
        title: 'Rename tab',
        actionLabel: 'Save',
        initialName: tab.name,
      ),
    );

    if (!context.mounted) return;

    if (newName != null && newName != tab.name) {
      await taskState.renameFilterTab(tab.id, newName);
    }
  }
}

enum _TabMenuAction { rename, delete }

class _AddTabButton extends StatelessWidget {
  const _AddTabButton({super.key, required this.onNewTabCreated});

  final ValueChanged<String> onNewTabCreated;

  @override
  Widget build(BuildContext context) {
    return IconButton(
      icon: Icon(
        Icons.add,
        size: 20,
        color: Theme.of(context).colorScheme.onSurfaceVariant,
      ),
      tooltip: 'New tab',
      onPressed: () => _showAddDialog(context),
    );
  }

  Future<void> _showAddDialog(BuildContext context) async {
    final name = await showAppSheet<String>(
      context,
      scrollControlled: true,
      builder: (_) => const _TabNameSheet(
        title: 'New tab',
        actionLabel: 'Create',
        hint: 'e.g. Work, Errands',
      ),
    );

    if (name != null && name.isNotEmpty) {
      onNewTabCreated(name);
    }
  }
}

/// Name entry for a new or renamed tab. Pops with the trimmed name, or `null`
/// on cancel; the action stays disabled while the name is blank.
class _TabNameSheet extends StatefulWidget {
  const _TabNameSheet({
    required this.title,
    required this.actionLabel,
    this.initialName = '',
    this.hint = 'Tab name',
  });

  final String title;
  final String actionLabel;
  final String initialName;
  final String hint;

  @override
  State<_TabNameSheet> createState() => _TabNameSheetState();
}

class _TabNameSheetState extends State<_TabNameSheet> {
  late final TextEditingController _controller;

  @override
  void initState() {
    super.initState();
    _controller = TextEditingController(text: widget.initialName);
    if (widget.initialName.isNotEmpty) {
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

  void _save(String value) {
    final name = value.trim();
    if (name.isEmpty) return;
    Navigator.pop(context, name);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        ValueListenableBuilder<TextEditingValue>(
          valueListenable: _controller,
          builder: (context, value, _) => AppSheetActionBar(
            title: widget.title,
            onCancel: () => Navigator.pop(context),
            actionLabel: widget.actionLabel,
            onAction: value.text.trim().isEmpty
                ? null
                : () => _save(value.text),
          ),
        ),
        Padding(
          padding: const EdgeInsets.all(AppSpace.lg),
          // Matches the task editor's description field.
          child: TextField(
            controller: _controller,
            autofocus: true,
            maxLines: 1,
            textCapitalization: TextCapitalization.words,
            textInputAction: TextInputAction.done,
            style: theme.textTheme.titleLarge,
            onSubmitted: _save,
            decoration: InputDecoration(
              hintText: widget.hint,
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
