import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/services/sync_error.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

/// Reports how a sync went: a short success note, or a readable failure with
/// a Details action that shows the underlying error.
///
/// [error] is what `TaskState.sync` returned; `null` means it worked.
void showSyncResultSnackBar(
  BuildContext context,
  String? error, {
  bool automatic = false,
}) {
  final colorScheme = Theme.of(context).colorScheme;
  final messenger = ScaffoldMessenger.of(context);

  if (error == null) {
    messenger
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(
            automatic ? 'Auto-synced successfully' : 'Sync complete',
            style: TextStyle(color: colorScheme.onPrimaryContainer),
          ),
          backgroundColor: colorScheme.primaryContainer,
          duration: const Duration(seconds: 2),
        ),
      );
    return;
  }

  final failure = describeSyncError(error);
  messenger
    ..hideCurrentSnackBar()
    ..showSnackBar(
      SnackBar(
        content: Text(
          automatic ? 'Auto-sync failed. ${failure.message}' : failure.message,
          style: TextStyle(color: colorScheme.onError),
        ),
        backgroundColor: colorScheme.error,
        persist: false,
        duration: const Duration(seconds: 8),
        action: SnackBarAction(
          label: 'Details',
          textColor: colorScheme.onError,
          onPressed: () {
            if (!context.mounted) return;
            _showDetails(context, failure.detail);
          },
        ),
      ),
    );
}

void _showDetails(BuildContext context, String detail) {
  showAppSheet<void>(
    context,
    scrollControlled: true,
    builder: (context) {
      final theme = Theme.of(context);
      return SingleChildScrollView(
        padding: const EdgeInsets.fromLTRB(
          AppSpace.lg,
          AppSpace.sm,
          AppSpace.lg,
          AppSpace.xl,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Sync error', style: theme.textTheme.titleMedium),
            const SizedBox(height: AppSpace.sm),
            SelectableText(
              detail,
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
          ],
        ),
      );
    },
  );
}
