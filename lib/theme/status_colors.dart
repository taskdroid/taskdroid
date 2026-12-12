import 'package:material_ui/material_ui.dart';

/// Colours the seeded scheme doesn't provide.
///
/// The indigo seed makes `error` salmon and `tertiary` pink, which read as the
/// same colour in a 10 px dot. Priority and urgency need a distinct middle
/// step, so amber is defined here per brightness, tuned to sit next to the
/// scheme's own `error` and `primary`.
abstract final class AppStatusColors {
  static const Color _amberLight = Color(0xFF8A5200);
  static const Color _amberDark = Color(0xFFF2B84B);

  /// Amber for "needs attention soon": medium priority, mid urgency.
  static Color warning(ColorScheme scheme) =>
      scheme.brightness == Brightness.dark ? _amberDark : _amberLight;

  /// High red, medium amber, low primary; `null` when there is no priority.
  static Color? priority(String? priority, ColorScheme scheme) {
    return switch (priority) {
      'H' => scheme.error,
      'M' => warning(scheme),
      'L' => scheme.primary,
      _ => null,
    };
  }
}
