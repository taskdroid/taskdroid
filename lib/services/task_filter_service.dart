import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/models/task_queue_view.dart';
import 'package:taskdroid/services/task_query_language.dart';
import 'package:taskdroid/src/rust/api.dart';

/// Joins a context's read filter with the user's own filter.
String combineQueries(String contextQuery, String userQuery) {
  if (contextQuery.isEmpty) return userQuery;
  if (userQuery.isEmpty) return contextQuery;
  return '($contextQuery) ${asQueryOperand(userQuery)}';
}

class TaskFilterService {
  String _searchQuery = '';
  Set<String> _includeTags = <String>{};
  Set<String> _excludeTags = <String>{};
  FilterMatchMode _tagMatchMode = FilterMatchMode.and;
  Set<String> _includeProjects = <String>{};
  Set<String> _excludeProjects = <String>{};
  FilterMatchMode _projectMatchMode = FilterMatchMode.and;

  List<TaskView>? _cachedFilteredTasks;
  String? _lastFilterKey;
  String? _lastParsedSearchQuery;
  TaskQuery? _parsedSearchQuery;

  // --- getters
  String get searchQuery => _searchQuery;
  Set<String> get includeTags => _includeTags;
  Set<String> get excludeTags => _excludeTags;
  FilterMatchMode get tagMatchMode => _tagMatchMode;
  Set<String> get includeProjects => _includeProjects;
  Set<String> get excludeProjects => _excludeProjects;
  FilterMatchMode get projectMatchMode => _projectMatchMode;

  // --- modifiers
  void setSearchQuery(String query) {
    _searchQuery = query;
    _lastParsedSearchQuery = null;
    _parsedSearchQuery = null;
    _cachedFilteredTasks = null;
  }

  // Filter sets are replaced, never mutated in place, so a widget holding the
  // old set sees a new instance.
  static Set<String> _toggled(Set<String> values, String value) {
    final copy = Set<String>.from(values);
    if (!copy.remove(value)) copy.add(value);
    return copy;
  }

  void toggleTag(String tag) {
    _includeTags = _toggled(_includeTags, tag);
    _cachedFilteredTasks = null;
  }

  void toggleProject(String project) {
    _includeProjects = _toggled(_includeProjects, project);
    _cachedFilteredTasks = null;
  }

  void toggleExcludedTag(String tag) {
    _excludeTags = _toggled(_excludeTags, tag);
    _includeTags = Set<String>.from(_includeTags);
    if (_excludeTags.contains(tag)) _includeTags.remove(tag);
    _cachedFilteredTasks = null;
  }

  void toggleExcludedProject(String project) {
    _excludeProjects = _toggled(_excludeProjects, project);
    _includeProjects = Set<String>.from(_includeProjects);
    if (_excludeProjects.contains(project)) _includeProjects.remove(project);
    _cachedFilteredTasks = null;
  }

  void setTagFilters({
    required Set<String> include,
    required Set<String> exclude,
    required FilterMatchMode mode,
  }) {
    _includeTags = include;
    _excludeTags = exclude;
    _tagMatchMode = mode;
    _cachedFilteredTasks = null;
  }

  void setProjectFilters({
    required Set<String> include,
    required Set<String> exclude,
    required FilterMatchMode mode,
  }) {
    _includeProjects = include;
    _excludeProjects = exclude;
    _projectMatchMode = mode;
    _cachedFilteredTasks = null;
  }

  void clearFilters() {
    _searchQuery = '';
    _lastParsedSearchQuery = null;
    _parsedSearchQuery = null;
    _includeTags = <String>{};
    _excludeTags = <String>{};
    _tagMatchMode = FilterMatchMode.and;
    _includeProjects = <String>{};
    _excludeProjects = <String>{};
    _projectMatchMode = FilterMatchMode.and;
    _cachedFilteredTasks = null;
  }

  // --- query building
  String buildFilterQuery() {
    final parts = [
      ..._filterTerms(includeTags, excludeTags, tagMatchMode, '+', '-'),
      ..._filterTerms(
        includeProjects,
        excludeProjects,
        projectMatchMode,
        'project:',
        '-project:',
      ),
    ];
    final userQuery = _searchQuery.trim();
    if (parts.isEmpty) return userQuery;
    if (userQuery.isNotEmpty) parts.add(asQueryOperand(userQuery));
    return parts.join(' ');
  }

  // Query terms for one include/exclude pair; [mode] joins the included ones.
  List<String> _filterTerms(
    Set<String> include,
    Set<String> exclude,
    FilterMatchMode mode,
    String includePrefix,
    String excludePrefix,
  ) {
    final included = include.map((v) => '$includePrefix${_quoteToken(v)}');
    return [
      if (included.isNotEmpty)
        if (mode == FilterMatchMode.or)
          '(${included.join(' or ')})'
        else
          ...included,
      for (final value in exclude) '$excludePrefix${_quoteToken(value)}',
    ];
  }

  // quote token values for the rust query parser.
  String _quoteToken(String raw) {
    if (raw.contains(' ') ||
        raw.contains('\t') ||
        raw.contains(':') ||
        raw.contains('(') ||
        raw.contains(')')) {
      if (raw.contains('"') && raw.contains("'")) {
        return '"${raw.replaceAll('"', "'")}"';
      }
      if (raw.contains('"')) {
        return "'$raw'";
      }
      return '"$raw"';
    }
    return raw;
  }

  // --- query parsing (cached last)
  TaskQuery parseQuery(String effectiveSearchQuery) {
    if (_parsedSearchQuery != null &&
        _lastParsedSearchQuery == effectiveSearchQuery) {
      return _parsedSearchQuery!;
    }
    final parsed = parseTaskQuery(effectiveSearchQuery);
    _lastParsedSearchQuery = effectiveSearchQuery;
    _parsedSearchQuery = parsed;
    return parsed;
  }

  // --- client-side matching
  bool matchesTaskFilters(TaskView task, DateTime nowUtc) {
    final taskTags = task.tags.map((t) => t.toLowerCase()).toSet();
    if (!_passes(
      includeTags,
      excludeTags,
      tagMatchMode,
      (t) => taskTags.contains(t.toLowerCase()),
    )) {
      return false;
    }

    final project = task.project?.toLowerCase();
    if (includeProjects.isNotEmpty && (project == null || project.isEmpty)) {
      return false;
    }
    // A project filter also matches its sub-projects: "work" matches
    // "work.email".
    return _passes(includeProjects, excludeProjects, projectMatchMode, (p) {
      final filter = p.toLowerCase();
      return project != null &&
          (project == filter || project.startsWith('$filter.'));
    });
  }

  // Whether [matches] holds for any (OR) or every (AND) included value, and
  // for no excluded one.
  bool _passes(
    Set<String> include,
    Set<String> exclude,
    FilterMatchMode mode,
    bool Function(String value) matches,
  ) {
    if (include.isNotEmpty &&
        !(mode == FilterMatchMode.or
            ? include.any(matches)
            : include.every(matches))) {
      return false;
    }
    return !exclude.any(matches);
  }

  // --- fetch computation
  /// [source] is what the search applies to: the current queue, or every
  /// task when the search names a status. [queueView] only keys the cache.
  List<TaskView> getFilteredTasks({
    required List<TaskView> source,
    required TaskQueueView queueView,
    required String effectiveSearchQuery,
  }) {
    final parsedQuery = parseQuery(effectiveSearchQuery);
    final filterKey =
        '${queueView.name}:'
        '${_sortedStrings(includeTags).join(',')}:'
        '${_sortedStrings(excludeTags).join(',')}:'
        '${tagMatchMode.name}:'
        '${_sortedStrings(includeProjects).join(',')}:'
        '${_sortedStrings(excludeProjects).join(',')}:'
        '${projectMatchMode.name}:'
        '${parsedQuery.usesExplicitStatusScope ? 'explicit-status' : 'queue'}';

    if (_cachedFilteredTasks != null && _lastFilterKey == filterKey) {
      return _cachedFilteredTasks!;
    }

    final now = DateTime.now().toUtc();
    var filtered = source
        .where((task) => matchesTaskFilters(task, now))
        .toList();

    _cachedFilteredTasks = filtered;
    _lastFilterKey = filterKey;
    return filtered;
  }

  List<String> _sortedStrings(Iterable<String> values) {
    final sorted = values.toList()..sort();
    return sorted;
  }

  // --- used when context changes
  void invalidateCache() {
    _cachedFilteredTasks = null;
    _lastParsedSearchQuery = null;
    _parsedSearchQuery = null;
  }
}
