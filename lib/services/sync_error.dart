import 'package:taskdroid/widgets/server_test_result.dart'
    show isCertificateError;

/// A failed sync: a short [message] for the snackbar and the underlying
/// error as [detail], for the Details sheet.
class SyncFailure {
  const SyncFailure(this.message, this.detail);

  final String message;
  final String detail;
}

/// Turns the raw error text of a failed sync into something a person can act
/// on. Known causes get a plain sentence; anything else falls back to the
/// error itself, minus the bridge's wrapper.
SyncFailure describeSyncError(String raw) {
  final detail = _unwrap(raw);
  final lower = detail.toLowerCase();

  String? message;
  if (isCertificateError(detail)) {
    message =
        "Couldn't verify the server's certificate. If it uses a private CA, "
        'turn on "Trust user CA certificates" in Settings.';
  } else if (lower.contains('dns error') ||
      lower.contains('failed to lookup address') ||
      lower.contains('no address associated')) {
    message = "Couldn't find the server. Check the server URL.";
  } else if (lower.contains('connection refused')) {
    message =
        'The server refused the connection. Check the URL and that the '
        'server is running.';
  } else if (lower.contains('network is unreachable') ||
      lower.contains('no route to host')) {
    message = "Couldn't reach the server. Check your connection.";
  } else if (lower.contains('timed out')) {
    message = 'The server took too long to respond.';
  } else if (lower.contains('unsealing') || lower.contains('aead')) {
    message =
        "Couldn't decrypt the server's data. Check the encryption secret.";
  } else if (lower.contains('invalid uuid')) {
    message = "The client ID isn't a valid UUID.";
  } else if (lower.contains('expected content-type')) {
    message = "That URL doesn't look like a TaskChampion sync server.";
  } else if ((lower.contains('could not parse') && lower.contains('url')) ||
      lower.contains('relative url') ||
      lower.contains('builder error')) {
    message = "The server URL isn't valid.";
  } else if (_httpStatus.firstMatch(lower) case final match?) {
    final code = int.parse(match.group(1)!);
    message = code >= 500
        ? 'The server had a problem (HTTP $code). Try again later.'
        : 'The server rejected the request (HTTP $code).';
  } else if (lower.contains('error sending request for url')) {
    // TaskChampion wraps reqwest::Error in Error::Server(String), dropping the
    // underlying connect/TLS cause chain.
    message =
        "Couldn't reach the server. Check the URL, your connection, or "
        'private CA settings.';
  }

  return SyncFailure(message ?? 'Sync failed. Tap Details for more.', detail);
}

final _httpStatus = RegExp(r'http status (?:client|server) error \((\d{3})');

/// Strips `AnyhowException(...)` and the `Sync error: Sync failed:` prefixes
/// the Rust side adds.
String _unwrap(String raw) {
  var text = raw.trim();
  final wrapped = RegExp(r'^AnyhowException\((.*)\)$', dotAll: true);
  if (wrapped.firstMatch(text) case final match?) text = match.group(1)!;
  for (final prefix in const ['Sync error: ', 'Sync failed: ']) {
    if (text.startsWith(prefix)) text = text.substring(prefix.length);
  }
  return text.trim();
}
