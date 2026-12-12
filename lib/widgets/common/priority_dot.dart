import 'package:material_ui/material_ui.dart';

/// The 10 px priority mark used by task rows and the task detail screen:
/// H `error`, M `tertiary`, L `primary` at 60 %, anything else `outlineVariant`.
class PriorityDot extends StatelessWidget {
  const PriorityDot({super.key, required this.priority});

  final String? priority;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    final color = switch (priority) {
      'H' => colorScheme.error,
      'M' => colorScheme.tertiary,
      'L' => colorScheme.primary.withValues(alpha: 0.6),
      _ => colorScheme.outlineVariant,
    };

    return Container(
      width: 10,
      height: 10,
      decoration: BoxDecoration(shape: BoxShape.circle, color: color),
    );
  }
}
