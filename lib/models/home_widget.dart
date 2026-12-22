/// The choices made when a home-screen widget was placed.
///
/// The queries are copied from the context and filter tab at that moment, so
/// later changes in the app don't change what the widget shows. The ids only
/// preselect the same choices when the widget is set up again.
class HomeWidgetConfig {
  const HomeWidgetConfig({
    required this.isTaskList,
    required this.profileId,
    required this.title,
    this.contextId,
    this.tabId,
    this.query = '',
    this.writeQuery = '',
  });

  /// A task list, or a quick-add button.
  final bool isTaskList;
  final String profileId;
  final String title;
  final String? contextId;
  final String? tabId;

  /// The tasks a list shows.
  final String query;

  /// Defaults for tasks added from the widget.
  final String writeQuery;

  Map<String, dynamic> toJson() => {
    'isTaskList': isTaskList,
    'profileId': profileId,
    'title': title,
    'contextId': contextId,
    'tabId': tabId,
    'query': query,
    'writeQuery': writeQuery,
  };

  factory HomeWidgetConfig.fromJson(Map<String, dynamic> json) =>
      HomeWidgetConfig(
        isTaskList: json['isTaskList'] as bool? ?? true,
        profileId: json['profileId'] as String? ?? '',
        title: json['title'] as String? ?? '',
        contextId: json['contextId'] as String?,
        tabId: json['tabId'] as String?,
        query: json['query'] as String? ?? '',
        writeQuery: json['writeQuery'] as String? ?? '',
      );
}

/// What a tap on a widget asks for: a new task, one task, or just the app.
enum HomeWidgetAction { add, task, list }

class HomeWidgetLaunch {
  const HomeWidgetLaunch({
    required this.action,
    required this.config,
    this.uuid,
  });

  final HomeWidgetAction action;
  final HomeWidgetConfig config;
  final String? uuid;
}
