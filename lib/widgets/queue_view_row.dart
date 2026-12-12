import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/models/task_queue_view.dart' show TaskQueueView;
import 'package:taskdroid/theme/tokens.dart';

class BroadResultsBar extends StatelessWidget {
  const BroadResultsBar({
    super.key,
    required this.resultCount,
    required this.isSearchVisible,
    required this.hasActiveFilters,
    required this.onToggleSearch,
  });

  final int resultCount;
  final bool isSearchVisible;
  final bool hasActiveFilters;
  final VoidCallback onToggleSearch;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Padding(
      padding: const EdgeInsets.fromLTRB(
        AppSpace.lg,
        AppSpace.sm,
        AppSpace.xs,
        AppSpace.sm,
      ),
      child: Row(
        children: [
          Icon(Icons.filter_list, size: 18, color: theme.colorScheme.primary),
          const SizedBox(width: AppSpace.sm),
          Expanded(
            child: Text(
              'Matching tasks ($resultCount)',
              style: theme.textTheme.titleSmall?.copyWith(
                fontWeight: FontWeight.w600,
                color: theme.colorScheme.onSurface,
              ),
            ),
          ),
          IconButton(
            onPressed: onToggleSearch,
            icon: Stack(
              children: [
                Icon(isSearchVisible ? Icons.search_off : Icons.search),
                if (hasActiveFilters)
                  Positioned(
                    right: 0,
                    top: 0,
                    child: Container(
                      width: 8,
                      height: 8,
                      decoration: BoxDecoration(
                        color: theme.colorScheme.primary,
                        shape: BoxShape.circle,
                      ),
                    ),
                  ),
              ],
            ),
            color: isSearchVisible || hasActiveFilters
                ? theme.colorScheme.primary
                : theme.colorScheme.onSurfaceVariant,
            tooltip: 'Toggle query',
          ),
        ],
      ),
    );
  }
}

class QueueViewRow extends StatelessWidget {
  const QueueViewRow({
    super.key,
    required this.selected,
    required this.readyCount,
    required this.waitingCount,
    required this.scheduledCount,
    required this.onSelected,
    required this.isSearchVisible,
    required this.onToggleSearch,
    required this.hasActiveFilters,
  });

  final TaskQueueView selected;
  final int readyCount;
  final int waitingCount;
  final int scheduledCount;
  final ValueChanged<TaskQueueView> onSelected;
  final bool isSearchVisible;
  final VoidCallback onToggleSearch;
  final bool hasActiveFilters;

  String _formatCount(int count) {
    if (count < 1000) return '$count';
    if (count < 1000000) {
      final value = count / 1000;
      final text = value >= 100
          ? value.toStringAsFixed(0)
          : value.toStringAsFixed(1);
      return '${text.endsWith('.0') ? text.substring(0, text.length - 2) : text}k';
    }
    final value = count / 1000000;
    final text = value >= 100
        ? value.toStringAsFixed(0)
        : value.toStringAsFixed(1);
    return '${text.endsWith('.0') ? text.substring(0, text.length - 2) : text}M';
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    final segments = [
      (TaskQueueView.ready, 'Ready', readyCount, Icons.task_alt),
      (TaskQueueView.waiting, 'Waiting', waitingCount, Icons.hourglass_empty),
      (TaskQueueView.scheduled, 'Scheduled', scheduledCount, Icons.schedule),
    ];

    // The search button's glyph, not its 48 px touch target, lines up with
    // the 16 px page gutter, so the right padding is the gutter minus the
    // target's inset.
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        AppSpace.lg,
        AppSpace.sm,
        AppSpace.xs,
        AppSpace.sm,
      ),
      child: Row(
        children: [
          Expanded(
            child: LayoutBuilder(
              builder: (context, constraints) {
                final showIcons = constraints.maxWidth >= 360;
                return Container(
                  padding: const EdgeInsets.all(AppSpace.xs / 2),
                  decoration: ShapeDecoration(
                    color: theme.colorScheme.surfaceContainerHighest,
                    shape: const StadiumBorder(),
                  ),
                  child: Row(
                    children: [
                      // Each segment's share follows its text, so a long
                      // label with a big count gets the room it needs
                      // instead of an equal third.
                      for (final (view, label, count, icon) in segments)
                        Expanded(
                          flex: label.length + _formatCount(count).length + 4,
                          child: _segment(
                            context,
                            view,
                            label,
                            count,
                            icon,
                            showIcons,
                          ),
                        ),
                    ],
                  ),
                );
              },
            ),
          ),
          IconButton(
            onPressed: onToggleSearch,
            icon: Stack(
              children: [
                Icon(isSearchVisible ? Icons.search_off : Icons.search),
                if (hasActiveFilters)
                  Positioned(
                    right: 0,
                    top: 0,
                    child: Container(
                      decoration: BoxDecoration(
                        color: theme.colorScheme.primary,
                        borderRadius: BorderRadius.circular(AppSpace.xs),
                      ),
                      width: 8,
                      height: 8,
                    ),
                  ),
              ],
            ),
            color: isSearchVisible || hasActiveFilters
                ? theme.colorScheme.primary
                : theme.colorScheme.onSurfaceVariant,
            tooltip: 'Toggle query',
          ),
        ],
      ),
    );
  }

  Widget _segment(
    BuildContext context,
    TaskQueueView view,
    String label,
    int count,
    IconData icon,
    bool showIcon,
  ) {
    final theme = Theme.of(context);
    final active = selected == view;
    final foreground = active
        ? theme.colorScheme.onSecondaryContainer
        : theme.colorScheme.onSurfaceVariant;
    final style = theme.textTheme.labelMedium?.copyWith(
      color: foreground,
      fontWeight: active ? FontWeight.w600 : FontWeight.w500,
    );

    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: () => onSelected(view),
      child: AnimatedContainer(
        duration: AppMotion.of(context, AppMotion.fast),
        curve: AppMotion.standard,
        padding: const EdgeInsets.symmetric(
          horizontal: AppSpace.xs + AppSpace.xs / 2,
          vertical: AppSpace.sm,
        ),
        decoration: ShapeDecoration(
          color: active ? theme.colorScheme.secondaryContainer : null,
          shape: const StadiumBorder(),
        ),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.center,
          mainAxisSize: MainAxisSize.min,
          children: [
            if (showIcon) ...[
              Icon(icon, size: 16, color: foreground),
              const SizedBox(width: AppSpace.xs),
            ],
            // The label gives way first; the count is the point of the
            // segment and never truncates.
            Flexible(
              child: Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: style,
              ),
            ),
            const SizedBox(width: AppSpace.xs),
            Text(
              _formatCount(count),
              key: ValueKey('queue-count-${view.name}'),
              maxLines: 1,
              style: style?.copyWith(
                fontWeight: FontWeight.w700,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
