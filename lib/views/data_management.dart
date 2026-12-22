import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:provider/provider.dart';
import 'package:taskdroid/providers/task_state.dart';
import 'package:taskdroid/services/backup_file_io.dart';
import 'package:taskdroid/theme/tokens.dart';
import 'package:taskdroid/widgets/app_drawer.dart';
import 'package:taskdroid/widgets/common/app_confirm_dialog.dart';
import 'package:taskdroid/widgets/common/app_list_row.dart';
import 'package:taskdroid/widgets/common/app_section_card.dart';
import 'package:taskdroid/widgets/common/app_section_header.dart';

class DataManagementPage extends StatefulWidget {
  const DataManagementPage({super.key});

  @override
  State<DataManagementPage> createState() => _DataManagementPageState();
}

class _DataManagementPageState extends State<DataManagementPage>
    with SingleTickerProviderStateMixin {
  late TabController _tabController;
  final TextEditingController _importController = TextEditingController();
  bool _includeDeleted = false;
  bool _isExporting = false;
  bool _isImporting = false;
  String? _exportResult;

  @override
  void initState() {
    super.initState();
    _tabController = TabController(length: 2, vsync: this);
  }

  @override
  void dispose() {
    _tabController.dispose();
    _importController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Scaffold(
      appBar: AppBar(
        title: const Text('Data Management'),
        bottom: TabBar(
          controller: _tabController,
          indicatorSize: TabBarIndicatorSize.tab,
          dividerColor: Colors.transparent,
          tabs: const [
            Tab(text: 'Export'),
            Tab(text: 'Import'),
          ],
        ),
      ),
      drawer: const AppDrawer(currentRoute: '/data'),
      body: Consumer<TaskState>(
        builder: (context, taskState, _) {
          return TabBarView(
            controller: _tabController,
            children: [
              _buildExportTab(context, taskState, theme),
              _buildImportTab(context, taskState, theme),
            ],
          );
        },
      ),
    );
  }

  static const _tabPadding = EdgeInsets.fromLTRB(
    AppSpace.lg,
    AppSpace.lg,
    AppSpace.lg,
    AppSpace.xl,
  );

  static final _buttonStyle = ButtonStyle(
    shape: const WidgetStatePropertyAll(StadiumBorder()),
    minimumSize: const WidgetStatePropertyAll(Size.fromHeight(AppRow.single)),
  );

  Widget _buildDescription(ThemeData theme, String text) {
    return Text(
      text,
      style: theme.textTheme.bodyMedium?.copyWith(
        color: theme.colorScheme.onSurfaceVariant,
      ),
    );
  }

  Widget _buildExportTab(
    BuildContext context,
    TaskState taskState,
    ThemeData theme,
  ) {
    return SingleChildScrollView(
      padding: _tabPadding,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const AppSectionHeader('Backup & Export'),
          _buildDescription(
            theme,
            'A Taskwarrior-compatible JSON backup. '
            'Import it in Taskwarrior 3 or another profile.',
          ),
          const SizedBox(height: AppSpace.xl),

          AppSectionCard(
            child: AppListRow.toggle(
              title: 'Include history',
              subtitle: 'Export completed and deleted tasks',
              value: _includeDeleted,
              onChanged: (val) {
                setState(() {
                  _includeDeleted = val;
                  _exportResult = null;
                });
              },
            ),
          ),

          const SizedBox(height: AppSpace.xl),
          FilledButton.icon(
            onPressed: _isExporting || _isImporting || taskState.isLoading
                ? null
                : () => _performExportToFile(context, taskState),
            icon: const Icon(Icons.save_alt_rounded),
            label: Text(
              _isExporting || taskState.isLoading
                  ? 'Processing...'
                  : 'Save Backup to File',
            ),
            style: _buttonStyle,
          ),

          const SizedBox(height: AppSpace.md),
          FilledButton.tonalIcon(
            onPressed: _isExporting || _isImporting || taskState.isLoading
                ? null
                : () => _performExport(context, taskState),
            icon: _isExporting || taskState.isLoading
                ? SizedBox(
                    width: 18,
                    height: 18,
                    child: CircularProgressIndicator(
                      strokeWidth: 2,
                      color: theme.colorScheme.onSecondaryContainer,
                    ),
                  )
                : const Icon(Icons.analytics_outlined),
            label: Text(
              _isExporting || taskState.isLoading
                  ? 'Processing...'
                  : 'Generate Backup JSON',
            ),
            style: _buttonStyle,
          ),

          if (_exportResult != null) ...[
            const SizedBox(height: AppSpace.xl),
            const AppSectionHeader('Export Result'),
            _buildCodePreview(context, _exportResult!),
          ],
        ],
      ),
    );
  }

  Widget _buildCodePreview(BuildContext context, String code) {
    final theme = Theme.of(context);

    return AppSectionCard(
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: AppSpace.lg,
              vertical: AppSpace.sm,
            ),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(
                  'TASKS_BACKUP.JSON',
                  style: theme.textTheme.labelSmall?.copyWith(
                    letterSpacing: 1.1,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                IconButton(
                  icon: const Icon(Icons.copy_rounded, size: 18),
                  tooltip: 'Copy',
                  visualDensity: VisualDensity.compact,
                  onPressed: () {
                    Clipboard.setData(ClipboardData(text: code));
                    ScaffoldMessenger.of(context).showSnackBar(
                      const SnackBar(content: Text('Copied to clipboard')),
                    );
                  },
                ),
              ],
            ),
          ),
          const SizedBox(height: AppSpace.xs),
          SizedBox(
            height: 250,
            width: double.infinity,
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(AppSpace.lg),
              child: SelectableText(
                code,
                style: theme.textTheme.bodySmall?.copyWith(
                  fontFamily: 'monospace',
                  height: 1.5,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildImportTab(
    BuildContext context,
    TaskState taskState,
    ThemeData theme,
  ) {
    return SingleChildScrollView(
      padding: _tabPadding,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const AppSectionHeader('Restore & Import'),
          _buildDescription(
            theme,
            'Paste a Taskwarrior export or Taskdroid backup. '
            'Tasks match by UUID, so re-importing updates them.',
          ),
          const SizedBox(height: AppSpace.xl),

          AppSectionCard(
            padding: const EdgeInsets.all(AppSpace.lg),
            child: Column(
              children: [
                TextField(
                  controller: _importController,
                  maxLines: 8,
                  decoration: const InputDecoration(
                    hintText: '[{"uuid": "...", "description": "..."}]',
                    alignLabelWithHint: true,
                  ),
                  style: theme.textTheme.bodySmall?.copyWith(
                    fontFamily: 'monospace',
                  ),
                ),
                const SizedBox(height: AppSpace.md),
                // Stacked full width: side by side, both labels wrap to two
                // lines on a phone.
                Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    OutlinedButton.icon(
                      onPressed: () async {
                        try {
                          final json = await pickBackupFile();
                          if (!mounted || json == null) return;
                          _importController.text = json;
                        } on Exception {
                          if (!context.mounted) return;
                          ScaffoldMessenger.of(context).showSnackBar(
                            const SnackBar(
                              content: Text('Failed to read the selected file'),
                            ),
                          );
                        }
                      },
                      icon: const Icon(Icons.folder_open_rounded),
                      label: const Text('Pick JSON File'),
                      style: _buttonStyle,
                    ),
                    const SizedBox(height: AppSpace.sm),
                    OutlinedButton.icon(
                      onPressed: () async {
                        final data = await Clipboard.getData(
                          Clipboard.kTextPlain,
                        );
                        if (!mounted || data?.text == null) return;
                        _importController.text = data!.text!;
                      },
                      icon: const Icon(Icons.paste_rounded),
                      label: const Text('Paste from Clipboard'),
                      style: _buttonStyle,
                    ),
                  ],
                ),
              ],
            ),
          ),

          const SizedBox(height: AppSpace.xl),
          FilledButton.icon(
            onPressed: _isImporting || _isExporting || taskState.isLoading
                ? null
                : () => _performImport(context, taskState),
            icon: const Icon(Icons.publish_rounded),
            label: Text(
              _isImporting || taskState.isLoading
                  ? 'Importing...'
                  : 'Start Import',
            ),
            style: _buttonStyle,
          ),
        ],
      ),
    );
  }

  Future<void> _performExport(BuildContext context, TaskState taskState) async {
    if (_isExporting || _isImporting) return;
    setState(() => _isExporting = true);
    try {
      final result = await _generateExport(context, taskState);
      if (!mounted || result == null) return;
      setState(() => _exportResult = result);
    } finally {
      if (mounted) setState(() => _isExporting = false);
    }
  }

  Future<void> _performExportToFile(
    BuildContext context,
    TaskState taskState,
  ) async {
    if (_isExporting || _isImporting) return;
    setState(() => _isExporting = true);
    try {
      final result = await _generateExport(context, taskState);
      if (!mounted || result == null) return;

      final now = DateTime.now();
      final date =
          '${now.year}-'
          '${now.month.toString().padLeft(2, '0')}-'
          '${now.day.toString().padLeft(2, '0')}';

      final saved = await saveBackupFile(
        result,
        suggestedName: 'taskdroid-backup-$date.json',
      );
      if (!context.mounted) return;

      final message = switch (saved) {
        true => 'Backup saved to file',
        false => 'Failed to save backup',
        null => 'Save cancelled',
      };
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(message), behavior: SnackBarBehavior.floating),
      );
    } finally {
      if (mounted) setState(() => _isExporting = false);
    }
  }

  Future<String?> _generateExport(
    BuildContext context,
    TaskState taskState,
  ) async {
    final count = await taskState.getTotalTaskCount(unfiltered: true);
    if (!context.mounted) return null;

    if (count > 500) {
      final confirm = await showAppConfirmDialog(
        context,
        title: 'Large Data Set',
        message:
            'You are about to export $count tasks. This may take a moment.',
        confirmLabel: 'Continue',
      );
      if (!confirm) return null;
    }

    if (!context.mounted) return null;

    final snackBar = ScaffoldMessenger.of(context).showSnackBar(
      const SnackBar(
        content: Row(
          children: [
            SizedBox(
              width: 20,
              height: 20,
              child: CircularProgressIndicator(strokeWidth: 2),
            ),
            SizedBox(width: AppSpace.md),
            Text('Generating export...'),
          ],
        ),
        duration: Duration(seconds: 30),
      ),
    );

    String? exported;
    try {
      exported = await taskState.exportData(includeDeleted: _includeDeleted);
    } finally {
      snackBar.close();
    }
    if (exported == null && context.mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Failed to export tasks'),
          behavior: SnackBarBehavior.floating,
        ),
      );
    }
    return exported;
  }

  Future<void> _performImport(BuildContext context, TaskState taskState) async {
    if (_isImporting || _isExporting) return;
    final json = _importController.text.trim();
    if (json.isEmpty) return;

    final confirm = await showAppConfirmDialog(
      context,
      title: 'Confirm Import',
      message:
          'This will merge these tasks into your current profile. This action '
          'can only be reverted using "Undo" if available.',
      confirmLabel: 'Import',
    );

    if (!confirm || !context.mounted) return;

    setState(() => _isImporting = true);
    String? error;
    try {
      error = await taskState.importData(json);
    } finally {
      if (mounted) setState(() => _isImporting = false);
    }
    if (!context.mounted) return;

    if (error == null) {
      _importController.clear();
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Import successful!'),
          behavior: SnackBarBehavior.floating,
        ),
      );
    } else {
      _showErrorDialog(context, error);
    }
  }

  void _showErrorDialog(BuildContext context, String message) {
    showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Import Failed'),
        content: Text(message),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('OK'),
          ),
        ],
      ),
    );
  }
}
