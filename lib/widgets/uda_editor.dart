import 'package:material_ui/material_ui.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/theme/tokens.dart';

class UdaEditor extends StatefulWidget {
  final List<UdaPair> initialUdas;
  final Function(List<UdaPair>) onChanged;

  const UdaEditor({
    super.key,
    required this.initialUdas,
    required this.onChanged,
  });

  @override
  State<UdaEditor> createState() => _UdaEditorState();
}

class _UdaEditorState extends State<UdaEditor> {
  late List<UdaRowModel> _rows;

  @override
  void initState() {
    super.initState();
    _rows = widget.initialUdas
        .map(
          (u) => UdaRowModel(
            keyController: TextEditingController(text: u.key),
            valueController: TextEditingController(text: u.value),
          ),
        )
        .toList();
  }

  @override
  void dispose() {
    for (var row in _rows) {
      row.dispose();
    }
    super.dispose();
  }

  void _notifyChanged() {
    final pairs = _rows
        .where((r) => r.keyController.text.trim().isNotEmpty)
        .map(
          (r) => UdaPair(
            key: r.keyController.text.trim(),
            value: r.valueController.text.trim(),
          ),
        )
        .toList();

    // deduplicate by key (last occurrence wins)
    final deduped = <String, UdaPair>{};
    for (final pair in pairs) {
      deduped[pair.key] = pair;
    }

    widget.onChanged(deduped.values.toList());
  }

  void _addRow() {
    final newRow = UdaRowModel(
      keyController: TextEditingController(),
      valueController: TextEditingController(),
    );
    setState(() {
      _rows.add(newRow);
    });

    // Focus the new row's key field once it is built.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_rows.contains(newRow)) return;
      newRow.keyFocus.requestFocus();
    });
  }

  void _removeRow(int index) {
    setState(() {
      _rows[index].dispose();
      _rows.removeAt(index);
    });
    _notifyChanged();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            // Same style as the task editor's own section titles.
            Text(
              'Custom Attributes',
              style: theme.textTheme.titleMedium?.copyWith(
                fontWeight: FontWeight.w600,
                color: colorScheme.onSurfaceVariant,
              ),
            ),
            TextButton.icon(
              onPressed: _addRow,
              icon: const Icon(Icons.add, size: 18),
              label: const Text('Add Attribute'),
            ),
          ],
        ),
        const SizedBox(height: AppSpace.sm),

        if (_rows.isEmpty)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: AppSpace.md),
            child: Text(
              'No custom attributes defined',
              style: theme.textTheme.bodyMedium?.copyWith(
                color: colorScheme.onSurfaceVariant,
              ),
            ),
          ),

        for (final (index, row) in _rows.indexed) ...[
          if (index > 0) const SizedBox(height: AppSpace.sm),
          DecoratedBox(
            decoration: BoxDecoration(
              color: colorScheme.surfaceContainerHigh,
              borderRadius: BorderRadius.circular(AppRadius.input),
            ),
            child: Padding(
              padding: const EdgeInsetsDirectional.only(
                start: AppSpace.md,
                top: AppSpace.xs,
                bottom: AppSpace.xs,
              ),
              child: Row(
                children: [
                  Expanded(
                    flex: 2,
                    child: TextField(
                      controller: row.keyController,
                      focusNode: row.keyFocus,
                      style: theme.textTheme.bodyLarge?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                      decoration: _fieldDecoration('Key'),
                      onChanged: (_) => _notifyChanged(),
                    ),
                  ),
                  const SizedBox(width: AppSpace.md),
                  Expanded(
                    flex: 3,
                    child: TextField(
                      controller: row.valueController,
                      style: theme.textTheme.bodyLarge,
                      decoration: _fieldDecoration('Value'),
                      onChanged: (_) => _notifyChanged(),
                    ),
                  ),
                  IconButton(
                    icon: Icon(
                      Icons.delete_outline,
                      color: colorScheme.error,
                      size: 20,
                    ),
                    onPressed: () => _removeRow(index),
                    visualDensity: VisualDensity.compact,
                  ),
                ],
              ),
            ),
          ),
        ],
      ],
    );
  }

  /// Borderless and unfilled: the row's own fill is the field.
  static InputDecoration _fieldDecoration(String hint) {
    return InputDecoration(
      hintText: hint,
      isDense: true,
      filled: false,
      contentPadding: const EdgeInsets.symmetric(vertical: AppSpace.sm),
      border: InputBorder.none,
      enabledBorder: InputBorder.none,
      focusedBorder: InputBorder.none,
      disabledBorder: InputBorder.none,
      errorBorder: InputBorder.none,
      focusedErrorBorder: InputBorder.none,
    );
  }
}

class UdaRowModel {
  final TextEditingController keyController;
  final TextEditingController valueController;
  final FocusNode keyFocus = FocusNode();

  UdaRowModel({required this.keyController, required this.valueController});

  void dispose() {
    keyController.dispose();
    valueController.dispose();
    keyFocus.dispose();
  }
}
