import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/theme/tokens.dart';

/// Fades and slides a list row in on its first build.
///
/// Rows with an [index] below 8 start [AppMotion.stagger] apart; later rows
/// appear immediately. Rebuilding the same keyed row does not replay it.
class FadeSlideIn extends StatefulWidget {
  const FadeSlideIn({super.key, required this.index, required this.child});

  final int index;
  final Widget child;

  @override
  State<FadeSlideIn> createState() => _FadeSlideInState();
}

class _FadeSlideInState extends State<FadeSlideIn>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  Animation<double>? _opacity;
  Animation<Offset>? _position;
  bool _configured = false;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(vsync: this);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_configured) return;
    _configured = true;

    if (widget.index >= 8 || MediaQuery.disableAnimationsOf(context)) {
      _controller.value = 1;
      return;
    }

    final delay = AppMotion.stagger * widget.index;
    final total = AppMotion.normal + delay;
    _controller.duration = total;

    final start = delay.inMicroseconds / total.inMicroseconds;
    final curve = CurveTween(
      curve: Interval(start, 1, curve: AppMotion.standard),
    );
    _opacity = _controller.drive(curve);
    _position = _controller.drive(
      Tween(
        begin: const Offset(0, AppSpace.sm),
        end: Offset.zero,
      ).chain(curve),
    );
    _controller.forward();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final animate = widget.index < 8 && !MediaQuery.disableAnimationsOf(context);
    if (!animate) return widget.child;

    return FadeTransition(
      opacity: _opacity!,
      child: SlideTransition(position: _position!, child: widget.child),
    );
  }
}
