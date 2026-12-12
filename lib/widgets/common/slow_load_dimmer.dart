import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/theme/tokens.dart';

/// Dims the task body only when a load has been running for a while, so quick
/// reloads (marking a task done, debounced search keystrokes) do not flash.
class SlowLoadDimmer extends StatefulWidget {
  const SlowLoadDimmer({
    super.key,
    required this.isLoading,
    required this.child,
  });

  /// How long a load may run before the body dims.
  static const Duration delay = Duration(milliseconds: 300);

  final bool isLoading;
  final Widget child;

  @override
  State<SlowLoadDimmer> createState() => _SlowLoadDimmerState();
}

class _SlowLoadDimmerState extends State<SlowLoadDimmer> {
  Timer? _timer;
  bool _dimmed = false;

  @override
  void initState() {
    super.initState();
    _sync();
  }

  @override
  void didUpdateWidget(covariant SlowLoadDimmer oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.isLoading != widget.isLoading) _sync();
  }

  void _sync() {
    _timer?.cancel();
    if (!widget.isLoading) {
      // Direct assignment: a rebuild is already scheduled.
      _dimmed = false;
      return;
    }
    _timer = Timer(SlowLoadDimmer.delay, () {
      if (mounted && widget.isLoading) {
        setState(() => _dimmed = true);
      }
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedOpacity(
      duration: AppMotion.of(context, AppMotion.fast),
      opacity: _dimmed ? 0.65 : 1.0,
      child: widget.child,
    );
  }
}
