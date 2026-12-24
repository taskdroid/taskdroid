import 'package:material_ui/material_ui.dart';

/// Shown when a recurring template is swiped or marked done.
const recurringTemplateDoneMessage =
    'Recurring series templates cannot be completed. Delete the series or set '
    'Repeat Until instead.';

/// Reports a task action such as done or delete: [error] in the error
/// colours, otherwise [success] with an Undo that calls [onUndo]. Replaces
/// whatever snackbar is showing, so quick repeated actions do not queue.
void showTaskActionSnackBar(
  BuildContext context, {
  required String? error,
  String success = '',
  Future<String?> Function()? onUndo,
}) {
  final colorScheme = Theme.of(context).colorScheme;
  final messenger = ScaffoldMessenger.of(context);
  final isError = error != null;
  messenger
    ..hideCurrentSnackBar()
    ..showSnackBar(
      SnackBar(
        content: Text(
          error ?? success,
          style: isError ? TextStyle(color: colorScheme.onError) : null,
        ),
        backgroundColor: isError ? colorScheme.error : null,
        behavior: SnackBarBehavior.floating,
        // Undo reverts the latest change, so it must not outlive this one. A
        // snackbar with an action otherwise stays until dismissed.
        persist: false,
        action: isError || onUndo == null
            ? null
            : SnackBarAction(
                label: 'Undo',
                onPressed: () async {
                  final undoError = await onUndo();
                  if (undoError == null || !messenger.mounted) return;
                  messenger
                    ..hideCurrentSnackBar()
                    ..showSnackBar(
                      SnackBar(
                        content: Text(
                          undoError,
                          style: TextStyle(color: colorScheme.onError),
                        ),
                        backgroundColor: colorScheme.error,
                        behavior: SnackBarBehavior.floating,
                      ),
                    );
                },
              ),
      ),
    );
}
