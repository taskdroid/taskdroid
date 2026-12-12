import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

Future<void> showTagFilterSheet(BuildContext context, TaskState taskState) {
  return _showIncludeExcludeFilterSheet(
    context,
    'Filter by Tags',
    taskState.allTags,
    initialInclude: taskState.includeTags,
    initialExclude: taskState.excludeTags,
    initialMode: taskState.tagMatchMode,
    onApply: (include, exclude, mode) {
      taskState.setTagFilters(include: include, exclude: exclude, mode: mode);
    },
  );
}

Future<void> showProjectFilterSheet(BuildContext context, TaskState taskState) {
  return _showIncludeExcludeFilterSheet(
    context,
    'Filter by Projects',
    taskState.allProjects,
    initialInclude: taskState.includeProjects,
    initialExclude: taskState.excludeProjects,
    initialMode: taskState.projectMatchMode,
    onApply: (include, exclude, mode) {
      taskState.setProjectFilters(
        include: include,
        exclude: exclude,
        mode: mode,
      );
    },
  );
}

Future<void> _showIncludeExcludeFilterSheet(
  BuildContext context,
  String title,
  Set<String> allItems, {
  required Set<String> initialInclude,
  required Set<String> initialExclude,
  required FilterMatchMode initialMode,
  required void Function(Set<String>, Set<String>, FilterMatchMode) onApply,
}) {
  final theme = Theme.of(context);
  final include = Set<String>.from(initialInclude);
  final exclude = Set<String>.from(initialExclude);
  final sortedItems = allItems.toList()
    ..sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase()));
  return showAppSheet<void>(
    context,
    scrollControlled: true,
    builder: (context) {
      var mode = initialMode;
      var itemSearch = '';
      return StatefulBuilder(
        builder: (context, setModalState) {
          _FilterSelectionState stateFor(String item) {
            if (include.contains(item)) return _FilterSelectionState.include;
            if (exclude.contains(item)) return _FilterSelectionState.exclude;
            return _FilterSelectionState.none;
          }

          void cycleState(String item) {
            switch (stateFor(item)) {
              case _FilterSelectionState.none:
                include.add(item);
                exclude.remove(item);
              case _FilterSelectionState.include:
                include.remove(item);
                exclude.add(item);
              case _FilterSelectionState.exclude:
                exclude.remove(item);
            }
          }

          final visibleItems = sortedItems.where((item) {
            if (itemSearch.isEmpty) return true;
            return item.toLowerCase().contains(itemSearch.toLowerCase());
          }).toList();

          final mediaQuery = MediaQuery.of(context);
          final quickActionStyle = TextButton.styleFrom(
            padding: const EdgeInsets.symmetric(horizontal: AppSpace.sm),
            visualDensity: VisualDensity.compact,
          );

          void apply() {
            Navigator.pop(context);
            onApply(include, exclude, mode);
          }

          return ConstrainedBox(
            constraints: BoxConstraints(
              maxHeight:
                  (mediaQuery.size.height - mediaQuery.viewInsets.bottom) *
                  0.85,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                AppSheetActionBar(
                  title: title,
                  onCancel: () => Navigator.pop(context),
                  actionLabel: 'Apply',
                  onAction: apply,
                ),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
                  child: Row(
                    children: [
                      Text(
                        'Match mode',
                        style: theme.textTheme.bodyMedium?.copyWith(
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                      const Spacer(),
                      IconButton.outlined(
                        onPressed: () {
                          setModalState(() {
                            mode = mode == FilterMatchMode.and
                                ? FilterMatchMode.or
                                : FilterMatchMode.and;
                          });
                        },
                        icon: const Icon(Icons.sync_alt),
                        tooltip: 'Toggle AND/OR',
                      ),
                      const SizedBox(width: AppSpace.sm),
                      Text(
                        mode.name.toUpperCase(),
                        style: theme.textTheme.labelLarge,
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: AppSpace.sm),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
                  child: TextField(
                    decoration: const InputDecoration(
                      hintText: 'Search items...',
                      prefixIcon: Icon(Icons.search, size: 18),
                      isDense: true,
                    ),
                    onChanged: (value) {
                      setModalState(() {
                        itemSearch = value;
                      });
                    },
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
                  child: Wrap(
                    alignment: WrapAlignment.end,
                    spacing: AppSpace.sm,
                    runSpacing: AppSpace.sm,
                    children: [
                      TextButton(
                        style: quickActionStyle,
                        onPressed: () {
                          setModalState(() {
                            include.clear();
                            exclude.clear();
                          });
                        },
                        child: const Text('Clear'),
                      ),
                      if (visibleItems.isNotEmpty)
                        TextButton(
                          style: quickActionStyle,
                          onPressed: () {
                            setModalState(() {
                              for (final item in visibleItems) {
                                include.add(item);
                                exclude.remove(item);
                              }
                            });
                          },
                          child: const Text('Include visible'),
                        ),
                      if (visibleItems.isNotEmpty)
                        TextButton(
                          style: quickActionStyle,
                          onPressed: () {
                            setModalState(() {
                              for (final item in visibleItems) {
                                exclude.add(item);
                                include.remove(item);
                              }
                            });
                          },
                          child: const Text('Exclude visible'),
                        ),
                    ],
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: AppSpace.lg),
                  child: Wrap(
                    spacing: AppSpace.sm,
                    runSpacing: AppSpace.sm,
                    children: [
                      for (final state in _FilterSelectionState.values)
                        Chip(
                          avatar: Icon(
                            state.icon,
                            size: 14,
                            color: state == _FilterSelectionState.none
                                ? null
                                : state.onColor(theme.colorScheme),
                          ),
                          label: Text(
                            state.label,
                            style: state == _FilterSelectionState.none
                                ? null
                                : TextStyle(
                                    color: state.onColor(theme.colorScheme),
                                  ),
                          ),
                          visualDensity: VisualDensity.compact,
                          backgroundColor: state == _FilterSelectionState.none
                              ? null
                              : state.color(theme.colorScheme),
                        ),
                    ],
                  ),
                ),
                if (allItems.isEmpty)
                  Padding(
                    padding: const EdgeInsets.all(AppSpace.lg),
                    child: const Text('No items available'),
                  )
                else
                  Flexible(
                    child: SingleChildScrollView(
                      keyboardDismissBehavior:
                          ScrollViewKeyboardDismissBehavior.onDrag,
                      padding: const EdgeInsets.fromLTRB(
                        AppSpace.lg,
                        AppSpace.md,
                        AppSpace.lg,
                        0,
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            'Tap each item to cycle include/exclude/off',
                            style: theme.textTheme.bodySmall?.copyWith(
                              color: theme.colorScheme.onSurfaceVariant,
                            ),
                          ),
                          const SizedBox(height: AppSpace.sm),
                          if (visibleItems.isEmpty)
                            const Text('No items match your search')
                          else
                            Wrap(
                              spacing: AppSpace.sm,
                              runSpacing: AppSpace.sm,
                              children: visibleItems.map((item) {
                                final state = stateFor(item);
                                final isActive =
                                    state != _FilterSelectionState.none;
                                return FilterChip(
                                  showCheckmark: false,
                                  avatar: Icon(
                                    state.icon,
                                    size: 14,
                                    color: isActive
                                        ? state.onColor(theme.colorScheme)
                                        : null,
                                  ),
                                  label: Text(item),
                                  labelStyle: isActive
                                      ? TextStyle(
                                          color: state.onColor(
                                            theme.colorScheme,
                                          ),
                                        )
                                      : null,
                                  selected: isActive,
                                  selectedColor: state.color(theme.colorScheme),
                                  onSelected: (_) {
                                    setModalState(() {
                                      cycleState(item);
                                    });
                                  },
                                );
                              }).toList(),
                            ),
                        ],
                      ),
                    ),
                  ),
                const SizedBox(height: AppSpace.lg),
              ],
            ),
          );
        },
      );
    },
  );
}

/// An item's place in the filter, in the order the legend lists them.
enum _FilterSelectionState {
  include('Include', Icons.add),
  exclude('Exclude', Icons.remove),
  none('Off', Icons.radio_button_unchecked);

  const _FilterSelectionState(this.label, this.icon);

  final String label;
  final IconData icon;

  Color color(ColorScheme scheme) => switch (this) {
    include => scheme.primaryContainer,
    exclude => scheme.errorContainer,
    none => scheme.surfaceContainerHighest,
  };

  Color onColor(ColorScheme scheme) => switch (this) {
    include => scheme.onPrimaryContainer,
    exclude => scheme.onErrorContainer,
    none => scheme.onSurfaceVariant,
  };
}
