import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/theme/status_colors.dart';

/// The 10 px priority mark used by task rows and the task detail screen:
/// H red, M amber, L primary (see [AppStatusColors.priority]). A task without
/// a priority gets an empty slot of the same size, so rows stay aligned.
class PriorityDot extends StatelessWidget {
  const PriorityDot({super.key, required this.priority});

  final String? priority;

  @override
  Widget build(BuildContext context) {
    final color = AppStatusColors.priority(
      priority,
      Theme.of(context).colorScheme,
    );
    if (color == null) return const SizedBox(width: 10, height: 10);

    return Container(
      width: 10,
      height: 10,
      decoration: BoxDecoration(shape: BoxShape.circle, color: color),
    );
  }
}
