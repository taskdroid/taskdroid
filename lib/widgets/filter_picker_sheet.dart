import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

Future<void> showTagFilterSheet(
  BuildContext context,
  TaskState taskState,
) async {
  await showIncludeExcludeFilterSheet<String>(
    context,
    'Filter by Tags',
    taskState.allTags,
    initialInclude: taskState.includeTags,
    initialExclude: taskState.excludeTags,
    initialMode: taskState.tagMatchMode,
    modeLabel: 'Match mode',
    itemLabel: (tag) => tag,
    onApply: (include, exclude, mode) {
      taskState.setTagFilters(include: include, exclude: exclude, mode: mode);
    },
  );
}

Future<void> showProjectFilterSheet(
  BuildContext context,
  TaskState taskState,
) async {
  await showIncludeExcludeFilterSheet<String>(
    context,
    'Filter by Projects',
    taskState.allProjects,
    initialInclude: taskState.includeProjects,
    initialExclude: taskState.excludeProjects,
    initialMode: taskState.projectMatchMode,
    modeLabel: 'Match mode',
    itemLabel: (project) => project,
    onApply: (include, exclude, mode) {
      taskState.setProjectFilters(
        include: include,
        exclude: exclude,
        mode: mode,
      );
    },
  );
}

Future<void> showIncludeExcludeFilterSheet<T>(
  BuildContext context,
  String title,
  Set<T> allItems, {
  required Set<T> initialInclude,
  required Set<T> initialExclude,
  required FilterMatchMode initialMode,
  required String modeLabel,
  bool enableModeToggle = true,
  required String Function(T) itemLabel,
  required void Function(Set<T>, Set<T>, FilterMatchMode) onApply,
}) async {
  final theme = Theme.of(context);
  final include = Set<T>.from(initialInclude);
  final exclude = Set<T>.from(initialExclude);
  final sortedItems = allItems.toList()
    ..sort(
      (a, b) => itemLabel(a).toLowerCase().compareTo(itemLabel(b).toLowerCase()),
    );
  final applied = await showAppSheet<_IncludeExcludeSelection<T>>(
    context,
    scrollControlled: true,
    builder: (context) {
      var mode = initialMode;
      var itemSearch = '';
      return StatefulBuilder(
        builder: (context, setModalState) {
          _FilterSelectionState stateFor(T item) {
            if (include.contains(item)) return _FilterSelectionState.include;
            if (exclude.contains(item)) return _FilterSelectionState.exclude;
            return _FilterSelectionState.none;
          }

          void cycleState(T item) {
            final current = stateFor(item);
            switch (current) {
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
            return itemLabel(
              item,
            ).toLowerCase().contains(itemSearch.toLowerCase());
          }).toList();

          final mediaQuery = MediaQuery.of(context);
          final quickActionStyle = TextButton.styleFrom(
            padding: const EdgeInsets.symmetric(horizontal: AppSpace.sm),
            visualDensity: VisualDensity.compact,
          );

          void apply() {
            Navigator.pop(
              context,
              _IncludeExcludeSelection<T>(
                include: Set<T>.from(include),
                exclude: Set<T>.from(exclude),
                mode: mode,
              ),
            );
          }

          return ConstrainedBox(
            constraints: BoxConstraints(maxHeight: mediaQuery.size.height * 0.85),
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
                if (enableModeToggle) ...[
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: AppSpace.lg,
                    ),
                    child: Row(
                      children: [
                        Text(
                          modeLabel,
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
                ],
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
                      Chip(
                        avatar: const Icon(Icons.add, size: 14),
                        label: const Text('Include'),
                        visualDensity: VisualDensity.compact,
                        backgroundColor: theme.colorScheme.primaryContainer,
                      ),
                      Chip(
                        avatar: const Icon(Icons.remove, size: 14),
                        label: const Text('Exclude'),
                        visualDensity: VisualDensity.compact,
                        backgroundColor: theme.colorScheme.errorContainer,
                      ),
                      Chip(
                        avatar: const Icon(
                          Icons.radio_button_unchecked,
                          size: 14,
                        ),
                        label: const Text('Off'),
                        visualDensity: VisualDensity.compact,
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
                                final avatar = switch (state) {
                                  _FilterSelectionState.include => const Icon(
                                    Icons.add,
                                    size: 14,
                                  ),
                                  _FilterSelectionState.exclude => const Icon(
                                    Icons.remove,
                                    size: 14,
                                  ),
                                  _FilterSelectionState.none => const Icon(
                                    Icons.radio_button_unchecked,
                                    size: 14,
                                  ),
                                };
                                final selectedColor = switch (state) {
                                  _FilterSelectionState.include =>
                                    theme.colorScheme.primaryContainer,
                                  _FilterSelectionState.exclude =>
                                    theme.colorScheme.errorContainer,
                                  _FilterSelectionState.none =>
                                    theme.colorScheme.surfaceContainerHighest,
                                };
                                return FilterChip(
                                  avatar: avatar,
                                  label: Text(itemLabel(item)),
                                  selected: isActive,
                                  selectedColor: selectedColor,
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

  if (applied != null) {
    onApply(applied.include, applied.exclude, applied.mode);
  }
}

class _IncludeExcludeSelection<T> {
  const _IncludeExcludeSelection({
    required this.include,
    required this.exclude,
    required this.mode,
  });

  final Set<T> include;
  final Set<T> exclude;
  final FilterMatchMode mode;
}

enum _FilterSelectionState { none, include, exclude }
