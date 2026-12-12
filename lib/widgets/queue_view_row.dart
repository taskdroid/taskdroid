import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/services/task_queue_service.dart' show TaskQueueView;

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
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
      child: Row(
        children: [
          Icon(Icons.filter_list, size: 18, color: theme.colorScheme.primary),
          const SizedBox(width: 8),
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
            color: isSearchVisible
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

    Widget chip(TaskQueueView view, String label, int count, IconData icon) {
      final active = selected == view;
      return ChoiceChip(
        avatar: Icon(icon, size: 16),
        label: Text('$label (${_formatCount(count)})'),
        selected: active,
        onSelected: (_) => onSelected(view),
        showCheckmark: false,
        side: BorderSide(
          color: active
              ? Colors.transparent
              : theme.colorScheme.outline.withValues(alpha: 0.3),
        ),
      );
    }

    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
      child: Row(
        children: [
          Expanded(
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                children: [
                  chip(
                    TaskQueueView.ready,
                    'Ready',
                    readyCount,
                    Icons.task_alt,
                  ),
                  const SizedBox(width: 8),
                  chip(
                    TaskQueueView.waiting,
                    'Waiting',
                    waitingCount,
                    Icons.hourglass_empty,
                  ),
                  const SizedBox(width: 8),
                  chip(
                    TaskQueueView.scheduled,
                    'Scheduled',
                    scheduledCount,
                    Icons.schedule,
                  ),
                ],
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
                      decoration: BoxDecoration(
                        color: theme.colorScheme.primary,
                        borderRadius: BorderRadius.circular(6),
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
}
