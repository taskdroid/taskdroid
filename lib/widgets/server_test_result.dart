import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/theme/tokens.dart';

/// Whether a server-test failure [message] points at an untrusted certificate.
bool isCertificateError(String message) {
  final lower = message.toLowerCase();
  return lower.contains('certificate') || lower.contains('unknownissuer');
}

/// The outcome of a "test server" check: a tinted box with an icon and the
/// message, plus a private-CA hint when a failure looks like a certificate
/// problem.
class ServerTestResult extends StatelessWidget {
  const ServerTestResult({
    super.key,
    required this.message,
    required this.success,
  });

  final String message;
  final bool success;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final background = success
        ? colorScheme.primaryContainer
        : colorScheme.errorContainer;
    final foreground = success
        ? colorScheme.onPrimaryContainer
        : colorScheme.onErrorContainer;

    return DecoratedBox(
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(AppRadius.control),
      ),
      child: Padding(
        padding: const EdgeInsets.all(AppSpace.md),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Icon(
                  success ? Icons.check_circle_outline : Icons.error_outline,
                  size: 18,
                  color: foreground,
                ),
                const SizedBox(width: AppSpace.sm),
                Expanded(
                  child: Text(
                    message,
                    style: theme.textTheme.bodyMedium?.copyWith(
                      fontWeight: FontWeight.w600,
                      color: foreground,
                    ),
                  ),
                ),
              ],
            ),
            if (!success && isCertificateError(message)) ...[
              const SizedBox(height: AppSpace.xs),
              Text(
                'Using a private CA? Install it in Android Settings, '
                'then enable "Trust user CA certificates" in '
                'Taskdroid Settings, then test again.',
                style: theme.textTheme.bodySmall?.copyWith(color: foreground),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
