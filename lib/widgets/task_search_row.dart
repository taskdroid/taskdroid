import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/services/task_query_autocomplete.dart';
import 'package:taskdroid/services/task_query_language.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/common/app_sheet.dart';

const _capsuleBorder = OutlineInputBorder(
  borderRadius: BorderRadius.all(Radius.circular(999)),
  borderSide: BorderSide.none,
);

class TaskSearchAndFiltersRow extends StatefulWidget {
  const TaskSearchAndFiltersRow({
    super.key,
    required this.searchQuery,
    required this.parsedQuery,
    required this.onSearchChanged,
    required this.allTags,
    required this.allProjects,
    required this.includeTags,
    required this.excludeTags,
    required this.tagMatchMode,
    required this.includeProjects,
    required this.excludeProjects,
    required this.projectMatchMode,
    required this.onOpenTags,
    required this.onOpenProjects,
    required this.onRemoveTag,
    required this.onRemoveExcludedTag,
    required this.onRemoveProject,
    required this.onRemoveExcludedProject,
  });

  final String searchQuery;
  final TaskQuery parsedQuery;
  final ValueChanged<String> onSearchChanged;
  final Set<String> allTags;
  final Set<String> allProjects;
  final Set<String> includeTags;
  final Set<String> excludeTags;
  final FilterMatchMode tagMatchMode;
  final Set<String> includeProjects;
  final Set<String> excludeProjects;
  final FilterMatchMode projectMatchMode;
  final VoidCallback onOpenTags;
  final VoidCallback onOpenProjects;
  final ValueChanged<String> onRemoveTag;
  final ValueChanged<String> onRemoveExcludedTag;
  final ValueChanged<String> onRemoveProject;
  final ValueChanged<String> onRemoveExcludedProject;

  @override
  State<TaskSearchAndFiltersRow> createState() => _SearchAndFiltersRowState();
}

class _SearchAndFiltersRowState extends State<TaskSearchAndFiltersRow> {
  static const int _maxSuggestionRows = 6;

  late TextEditingController _searchController;
  List<TaskQuerySuggestion> _suggestions = const [];
  bool _isUpdatingController = false;
  Set<String> _stableTags = const {};
  Set<String> _stableProjects = const {};

  static const List<String> _queryExamples = [
    '+home project:work',
    'status:completed',
    'due.before:today',
    '+ready -blocked',
  ];

  void _applyExample(String suggestion) {
    _isUpdatingController = true;
    _searchController.text = suggestion;
    _searchController.selection = TextSelection.collapsed(
      offset: suggestion.length,
    );
    _isUpdatingController = false;
    _refreshSuggestions();
    widget.onSearchChanged(suggestion);
  }

  Future<void> _showSyntaxHelp(BuildContext context) async {
    final example = await showAppSheet<String>(
      context,
      scrollControlled: true,
      builder: (sheetContext) => _SearchSyntaxSheet(examples: _queryExamples),
    );
    if (example != null && mounted) _applyExample(example);
  }

  void _applySuggestion(TaskQuerySuggestion suggestion) {
    final completion = TaskQueryAutocomplete.applySuggestionToValue(
      value: _searchController.value,
      suggestion: suggestion,
    );
    _isUpdatingController = true;
    _searchController.value = TextEditingValue(
      text: completion.text,
      selection: TextSelection.collapsed(offset: completion.selectionOffset),
    );
    _isUpdatingController = false;
    _refreshSuggestions();
    widget.onSearchChanged(completion.text);
  }

  @override
  void initState() {
    super.initState();
    _searchController = TextEditingController(text: widget.searchQuery);
    _searchController.addListener(_handleSearchControllerChanged);
    _captureStableSuggestionSources();
    _suggestions = _buildSuggestions();
  }

  @override
  void didUpdateWidget(covariant TaskSearchAndFiltersRow oldWidget) {
    super.didUpdateWidget(oldWidget);
    _captureStableSuggestionSources();
    if (widget.searchQuery != _searchController.text) {
      _isUpdatingController = true;
      _searchController.value = _searchController.value.copyWith(
        text: widget.searchQuery,
        selection: TextSelection.collapsed(offset: widget.searchQuery.length),
      );
      _isUpdatingController = false;
      _refreshSuggestions();
    } else if (!setEquals(widget.allTags, oldWidget.allTags) ||
        !setEquals(widget.allProjects, oldWidget.allProjects)) {
      _refreshSuggestions();
    }
  }

  void _handleSearchControllerChanged() {
    if (_isUpdatingController) return;
    _refreshSuggestions();
  }

  void _refreshSuggestions() {
    final suggestions = _buildSuggestions();
    if (!mounted) {
      _suggestions = suggestions;
      return;
    }
    setState(() {
      _suggestions = suggestions;
    });
  }

  List<TaskQuerySuggestion> _buildSuggestions() {
    final effectiveTags = widget.allTags.isNotEmpty
        ? widget.allTags
        : _stableTags;
    final effectiveProjects = widget.allProjects.isNotEmpty
        ? widget.allProjects
        : _stableProjects;
    final selectionOffset = _searchController.selection.baseOffset < 0
        ? _searchController.text.length
        : _searchController.selection.baseOffset;
    return TaskQueryAutocomplete.suggestionsFor(
      query: _searchController.text,
      selectionOffset: selectionOffset,
      tags: effectiveTags,
      projects: effectiveProjects,
      limit: _maxSuggestionRows,
    );
  }

  void _captureStableSuggestionSources() {
    if (widget.allTags.isNotEmpty) {
      _stableTags = Set<String>.from(widget.allTags);
    }
    if (widget.allProjects.isNotEmpty) {
      _stableProjects = Set<String>.from(widget.allProjects);
    }
  }

  @override
  void dispose() {
    _searchController.removeListener(_handleSearchControllerChanged);
    _searchController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final hasFilters =
        widget.includeTags.isNotEmpty ||
        widget.excludeTags.isNotEmpty ||
        widget.includeProjects.isNotEmpty ||
        widget.excludeProjects.isNotEmpty;
    final theme = Theme.of(context);
    final showFilterBy =
        context.watch<AppState?>()?.showTagProjectFilters ?? true;

    return Padding(
      padding: const EdgeInsets.fromLTRB(
        AppSpace.lg,
        0,
        AppSpace.lg,
        AppSpace.sm,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          TextField(
            controller: _searchController,
            onChanged: widget.onSearchChanged,
            // The capsule is a fixed 44 px. The theme's 16 px vertical
            // content padding plus the text line doesn't fit in that, which
            // pushed the text off-centre and, once the query overflowed and
            // the field scrolled to the caret, scrolled it vertically too and
            // clipped it. Drop the vertical padding and centre the text.
            textAlignVertical: TextAlignVertical.center,
            decoration: InputDecoration(
              hintText: 'Search tasks...',
              isDense: true,
              contentPadding: const EdgeInsets.symmetric(
                horizontal: AppSpace.lg,
              ),
              filled: true,
              fillColor: theme.colorScheme.surfaceContainerHighest,
              constraints: const BoxConstraints(minHeight: 44, maxHeight: 44),
              border: _capsuleBorder,
              enabledBorder: _capsuleBorder,
              focusedBorder: _capsuleBorder,
              disabledBorder: _capsuleBorder,
              errorBorder: _capsuleBorder,
              focusedErrorBorder: _capsuleBorder,
              prefixIcon: Tooltip(
                message: 'Search syntax',
                child: InkWell(
                  onTap: () => _showSyntaxHelp(context),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 10,
                      vertical: 8,
                    ),
                    child: SizedBox(
                      width: 24,
                      height: 24,
                      child: Stack(
                        clipBehavior: Clip.none,
                        children: [
                          const Icon(Icons.search, size: 24),
                          Positioned(
                            left: -5,
                            bottom: -5,
                            child: Container(
                              padding: const EdgeInsets.all(1),
                              decoration: BoxDecoration(
                                shape: BoxShape.circle,
                                color: theme.colorScheme.surface,
                              ),
                              child: Icon(
                                Icons.info,
                                size: 11,
                                color: theme.colorScheme.primary,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
              prefixIconConstraints: const BoxConstraints(
                minWidth: 0,
                minHeight: 0,
              ),
              suffixIcon: _searchController.text.isEmpty
                  ? null
                  : IconButton(
                      icon: const Icon(Icons.clear, size: 20),
                      padding: const EdgeInsets.all(AppSpace.xs),
                      constraints: const BoxConstraints(),
                      visualDensity: VisualDensity.compact,
                      onPressed: () {
                        _searchController.clear();
                        widget.onSearchChanged('');
                      },
                    ),
              suffixIconConstraints: const BoxConstraints(
                minWidth: 0,
                minHeight: 0,
              ),
            ),
          ),
          if (_searchController.text.isNotEmpty) ...[
            if (_suggestions.isNotEmpty) ...[
              const SizedBox(height: 8),
              _QuerySuggestionDropdown(
                suggestions: _suggestions,
                iconForType: _suggestionIcon,
                onSelected: _applySuggestion,
              ),
            ],
            const SizedBox(height: 8),
            Container(
              width: double.infinity,
              padding: const EdgeInsets.symmetric(
                horizontal: AppSpace.md,
                vertical: AppSpace.sm,
              ),
              decoration: BoxDecoration(
                color: widget.parsedQuery.hasErrors
                    ? theme.colorScheme.errorContainer
                    : theme.colorScheme.secondaryContainer.withValues(
                        alpha: 0.7,
                      ),
                borderRadius: BorderRadius.circular(10),
              ),
              child: Row(
                children: [
                  Icon(
                    widget.parsedQuery.hasErrors
                        ? Icons.error_outline
                        : Icons.rule,
                    size: 16,
                    color: widget.parsedQuery.hasErrors
                        ? theme.colorScheme.onErrorContainer
                        : theme.colorScheme.onSecondaryContainer,
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      widget.parsedQuery.issues.isNotEmpty
                          ? widget.parsedQuery.issues.first.message
                          : widget.parsedQuery.isAdvanced
                          ? 'Advanced query parsed (${widget.parsedQuery.termCount} terms)'
                          : 'Text search mode',
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: widget.parsedQuery.hasErrors
                            ? theme.colorScheme.onErrorContainer
                            : theme.colorScheme.onSecondaryContainer,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
          if (showFilterBy) const SizedBox(height: AppSpace.sm),
          if (showFilterBy)
            Wrap(
              spacing: 8,
              runSpacing: 8,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    ActionChip(
                      avatar: const Icon(Icons.label_outline, size: 16),
                      label: Text(
                        widget.includeTags.isEmpty && widget.excludeTags.isEmpty
                            ? 'Tags'
                            : 'Tags (${widget.includeTags.length}/${widget.excludeTags.length})',
                      ),
                      onPressed: widget.onOpenTags,
                      backgroundColor:
                          widget.includeTags.isNotEmpty ||
                              widget.excludeTags.isNotEmpty
                          ? theme.colorScheme.primaryContainer
                          : null,
                    ),
                    const SizedBox(width: 8),
                    Icon(
                      widget.tagMatchMode == FilterMatchMode.and
                          ? Icons.call_merge
                          : Icons.alt_route,
                      size: 16,
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ],
                ),
                Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    ActionChip(
                      avatar: const Icon(Icons.folder_outlined, size: 16),
                      label: Text(
                        widget.includeProjects.isEmpty &&
                                widget.excludeProjects.isEmpty
                            ? 'Projects'
                            : 'Projects (${widget.includeProjects.length}/${widget.excludeProjects.length})',
                      ),
                      onPressed: widget.onOpenProjects,
                      backgroundColor:
                          widget.includeProjects.isNotEmpty ||
                              widget.excludeProjects.isNotEmpty
                          ? theme.colorScheme.primaryContainer
                          : null,
                    ),
                    const SizedBox(width: 8),
                    Icon(
                      widget.projectMatchMode == FilterMatchMode.and
                          ? Icons.call_merge
                          : Icons.alt_route,
                      size: 16,
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ],
                ),
              ],
            ),
          if (hasFilters) ...[
            const SizedBox(height: 8),
            Align(
              alignment: Alignment.centerLeft,
              child: Wrap(
                spacing: 6,
                runSpacing: 6,
                children: [
                  ...widget.includeTags.map(
                    (tag) => InputChip(
                      avatar: const Icon(Icons.add, size: 14),
                      label: Text(tag, style: const TextStyle(fontSize: 12)),
                      onDeleted: () => widget.onRemoveTag(tag),
                      visualDensity: VisualDensity.compact,
                    ),
                  ),
                  ...widget.excludeTags.map(
                    (tag) => InputChip(
                      avatar: const Icon(Icons.remove, size: 14),
                      label: Text(tag, style: const TextStyle(fontSize: 12)),
                      onDeleted: () => widget.onRemoveExcludedTag(tag),
                      visualDensity: VisualDensity.compact,
                    ),
                  ),
                  ...widget.includeProjects.map(
                    (project) => InputChip(
                      avatar: const Icon(Icons.add, size: 14),
                      label: Text(
                        project,
                        style: const TextStyle(fontSize: 12),
                      ),
                      onDeleted: () => widget.onRemoveProject(project),
                      visualDensity: VisualDensity.compact,
                    ),
                  ),
                  ...widget.excludeProjects.map(
                    (project) => InputChip(
                      avatar: const Icon(Icons.folder_outlined, size: 14),
                      label: Text(
                        project,
                        style: const TextStyle(fontSize: 12),
                      ),
                      onDeleted: () => widget.onRemoveExcludedProject(project),
                      visualDensity: VisualDensity.compact,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ],
      ),
    );
  }

  IconData _suggestionIcon(TaskQuerySuggestionType type) {
    return switch (type) {
      TaskQuerySuggestionType.operator => Icons.rule,
      TaskQuerySuggestionType.field => Icons.short_text,
      TaskQuerySuggestionType.value => Icons.label_outline,
      TaskQuerySuggestionType.flag => Icons.flag_outlined,
      TaskQuerySuggestionType.date => Icons.event_outlined,
    };
  }
}

class _SearchSyntaxSheet extends StatelessWidget {
  const _SearchSyntaxSheet({required this.examples});

  final List<String> examples;

  static const List<(String, String)> _tags = [
    ('+home', 'Task has this tag'),
    ('-blocked', 'Task does not have this tag'),
  ];

  static const List<(String, String)> _projects = [
    ('project:work', 'Project and its subprojects'),
    ('-project:someday', 'Exclude a project'),
  ];

  static const List<(String, String)> _fields = [
    ('status:pending', 'Filter by status'),
    ('priority:H', 'Filter by priority (H, M, L)'),
    ('due.before:today', 'Due before a date'),
  ];

  static const List<(String, String)> _operators = [
    ('+home project:work', 'All terms must match'),
    ('+home or +office', 'Either term matches'),
  ];

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const AppSheetHeader(
          title: 'Search syntax',
          subtitle:
              'Use Taskwarrior-style terms to narrow the list. '
              'Separate terms with spaces to require all of them.',
        ),
        Flexible(
          child: SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(
              AppSpace.lg,
              0,
              AppSpace.lg,
              AppSpace.xl,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                _section(theme, 'Tags', _tags),
                _section(theme, 'Projects', _projects),
                _section(theme, 'Status and dates', _fields),
                _section(theme, 'Combining terms', _operators),
                Text(
                  'Examples',
                  style: theme.textTheme.labelLarge?.copyWith(
                    color: theme.colorScheme.onSurfaceVariant,
                  ),
                ),
                const SizedBox(height: AppSpace.sm),
                Wrap(
                  spacing: AppSpace.sm,
                  runSpacing: AppSpace.sm,
                  children: [
                    for (final example in examples)
                      ActionChip(
                        label: Text(example),
                        onPressed: () => Navigator.pop(context, example),
                      ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _section(
    ThemeData theme,
    String title,
    List<(String, String)> entries,
  ) {
    final codeStyle = theme.textTheme.bodyMedium?.copyWith(
      fontFamily: 'monospace',
      fontWeight: FontWeight.w600,
      color: theme.colorScheme.primary,
    );
    final descriptionStyle = theme.textTheme.bodySmall?.copyWith(
      color: theme.colorScheme.onSurfaceVariant,
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: AppSpace.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            title,
            style: theme.textTheme.labelLarge?.copyWith(
              color: theme.colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: AppSpace.sm),
          for (final (code, description) in entries)
            Padding(
              padding: const EdgeInsets.only(bottom: 6),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(flex: 2, child: Text(code, style: codeStyle)),
                  const SizedBox(width: AppSpace.md),
                  Expanded(
                    flex: 3,
                    child: Text(description, style: descriptionStyle),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class _QuerySuggestionDropdown extends StatelessWidget {
  const _QuerySuggestionDropdown({
    required this.suggestions,
    required this.iconForType,
    required this.onSelected,
  });

  final List<TaskQuerySuggestion> suggestions;
  final IconData Function(TaskQuerySuggestionType type) iconForType;
  final ValueChanged<TaskQuerySuggestion> onSelected;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Material(
      elevation: 2,
      color: theme.colorScheme.surfaceContainerHighest,
      borderRadius: BorderRadius.circular(AppRadius.control),
      clipBehavior: Clip.antiAlias,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxHeight: 280),
        child: ListView.separated(
          padding: EdgeInsets.zero,
          shrinkWrap: true,
          itemCount: suggestions.length,
          separatorBuilder: (context, index) => Divider(
            height: 1,
            color: theme.colorScheme.outlineVariant.withValues(alpha: 0.5),
          ),
          itemBuilder: (context, index) {
            final suggestion = suggestions[index];
            return InkWell(
              onTap: () => onSelected(suggestion),
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 10,
                ),
                child: Row(
                  children: [
                    Icon(
                      iconForType(suggestion.type),
                      size: 18,
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Text(
                            suggestion.label,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: theme.textTheme.bodyMedium?.copyWith(
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                          const SizedBox(height: 2),
                          Text(
                            suggestion.detail,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: theme.colorScheme.onSurfaceVariant,
                            ),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 8),
                    Icon(
                      Icons.north_west,
                      size: 14,
                      color: theme.colorScheme.onSurfaceVariant.withValues(
                        alpha: 0.8,
                      ),
                    ),
                  ],
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}
