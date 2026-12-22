import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/models/home_widget.dart';
import 'package:taskdroid/services/home_widget_service.dart';
import 'package:taskdroid/services/task_filter_service.dart';
import 'package:taskdroid/services/task_tab_service.dart';
import 'package:taskdroid/src/rust/api.dart';
import 'package:taskdroid/views/widget_config.dart';

import 'test_task.dart';
import 'test_theme.dart';

const _channel = MethodChannel('org.taskdroid/home_widget');

class _FakeManager extends Fake implements TaskManager {
  int queries = 0;

  @override
  Future<TaskListResult> listTasks({required TaskFilter filter}) async {
    queries++;
    throw Exception('no database in tests');
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  final calls = <MethodCall>[];

  void mockChannel(Map<String, Object?> answers) {
    calls.clear();
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(_channel, (call) async {
          calls.add(call);
          return answers[call.method];
        });
  }

  group('buildWidgetSnapshot', () {
    final now = DateTime.utc(2026, 12, 22, 12);
    const tomorrow = '2026-12-23T00:00:00Z';
    const later = '2026-12-25T00:00:00Z';

    List<Map<String, dynamic>> rows(
      List<TaskView> tasks, [
      String query = '',
    ]) => (buildWidgetSnapshot(tasks, query, now: now)['tasks'] as List)
        .cast<Map<String, dynamic>>();

    test('lists ready tasks by urgency and drops finished ones', () {
      final result = rows([
        makeTask(uuid: 'low', urgency: 1),
        makeTask(uuid: 'done', status: TaskStatus.completed, urgency: 9),
        makeTask(uuid: 'high', urgency: 5, priority: 'H', due: tomorrow),
      ]);

      expect(result.map((r) => r['uuid']), ['high', 'low']);
      expect(result.first['priority'], 'H');
      expect(
        result.first['due'],
        DateTime.parse(tomorrow).millisecondsSinceEpoch,
      );
      expect(result.first, isNot(contains('visibleFrom')));
      expect(result.last, isNot(contains('due')));
    });

    test('keeps waiting and scheduled tasks until their later date', () {
      final result = rows([
        makeTask(uuid: 'both', wait: tomorrow, scheduled: later),
        makeTask(uuid: 'wait', wait: tomorrow, isWaiting: true),
      ]);

      expect(result.map((r) => (r['uuid'], r['visibleFrom'])), [
        ('wait', DateTime.parse(tomorrow).millisecondsSinceEpoch),
        ('both', DateTime.parse(later).millisecondsSinceEpoch),
      ]);
    });

    test('shows what a status query asks for, as given', () {
      final result = rows([
        makeTask(uuid: 'done', status: TaskStatus.completed),
        makeTask(uuid: 'wait', wait: tomorrow),
      ], 'status:completed or status:pending');

      expect(result.map((r) => r['uuid']), ['done', 'wait']);
      expect(result.last, isNot(contains('visibleFrom')));
    });
  });

  test('a tab and a context become one query', () {
    final tabQuery = TaskTabService().tabQuery(
      FilterTab(
        id: 't',
        name: 'Errands',
        searchQuery: 'milk',
        includeTags: {'a', 'b'},
        tagMatchMode: FilterMatchMode.or,
        excludeProjects: {'Big job'},
      ),
    );

    expect(tabQuery, '(+a or +b) -project:"Big job" milk');
    expect(combineQueries('+home', '+a milk'), '(+home) +a milk');
    expect(combineQueries('', tabQuery), tabQuery);
    expect(combineQueries('+home', ''), '+home');
  });

  test('a search with "or" stays inside the tab and context', () {
    final tab = FilterTab(
      id: 't',
      name: 'Errands',
      searchQuery: 'milk or bread',
      includeTags: {'home'},
    );

    expect(TaskTabService().tabQuery(tab), '+home (milk or bread)');
    expect(combineQueries('+work', 'milk || bread'), '(+work) (milk || bread)');
    expect(combineQueries('+work', 'order for xorg'), '(+work) order for xorg');
    expect(combineQueries('', 'milk or bread'), 'milk or bread');
  });

  group('HomeWidgetService', () {
    String config(String profileId, {bool isTaskList = true}) => jsonEncode(
      HomeWidgetConfig(
        isTaskList: isTaskList,
        profileId: profileId,
        title: 'x',
        writeQuery: '+w',
      ).toJson(),
    );

    test('reads the tap that opened the app', () async {
      mockChannel({
        'takeLaunch': {'action': 'task', 'config': config('p1'), 'uuid': 'u1'},
      });

      final launch = await HomeWidgetService(enabled: true).takeLaunch();

      expect(launch?.action, HomeWidgetAction.task);
      expect(launch?.uuid, 'u1');
      expect(launch?.config.profileId, 'p1');
      expect(launch?.config.writeQuery, '+w');
    });

    test('clearing a profile only empties its own lists', () async {
      mockChannel({
        'listWidgets': [
          {'id': 1, 'config': config('p1')},
          {'id': 2, 'config': config('p2')},
          {'id': 3, 'config': config('p1', isTaskList: false)},
        ],
      });

      await HomeWidgetService(enabled: true).clearProfile('p1');

      final saves = calls.where((c) => c.method == 'saveSnapshot').toList();
      expect(saves.map((c) => c.arguments['id']), [1]);
      // Lets the native side skip a widget that was set up again meanwhile.
      expect(saves.single.arguments['config'], config('p1'));
      expect(jsonDecode(saves.single.arguments['snapshot'] as String), {
        'tasks': <Object?>[],
        'message': 'Profile deleted',
      });
    });

    test('refreshes queued during a refresh keep every profile', () async {
      mockChannel({
        'listWidgets': [
          for (final id in ['p1', 'p2', 'p3']) {'id': 1, 'config': config(id)},
        ],
      });
      final service = HomeWidgetService(enabled: true);
      final managers = {
        for (final id in ['p1', 'p2', 'p3']) id: _FakeManager(),
      };

      await Future.wait([
        for (final MapEntry(:key, :value) in managers.entries)
          service.refreshProfile(key, value),
      ]);

      expect(managers.values.map((m) => m.queries), [1, 1, 1]);
    });

    test('does nothing off Android', () async {
      mockChannel({});
      await HomeWidgetService(enabled: false).clearProfile('p1');
      expect(await HomeWidgetService(enabled: false).takeLaunch(), isNull);
      expect(calls, isEmpty);
    });
  });

  group('WidgetConfigPage', () {
    Map<String, dynamic> profile(String id) => {'id': id, 'name': 'Name $id'};

    setUp(() {
      FlutterSecureStorage.setMockInitialValues({
        'taskwarrior_profiles': jsonEncode([profile('p1'), profile('p2')]),
        'taskwarrior_current_profile_id': 'p1',
      });
      SharedPreferences.setMockInitialValues({
        'contexts_p2': jsonEncode([
          {
            'id': 'c',
            'name': 'Work',
            'searchQuery': 'project:work',
            'writeQuery': 'project:work +w',
          },
        ]),
        'filter_tabs_p2': jsonEncode([
          {'id': 'all', 'name': 'Everything'},
          {'id': 'due', 'name': 'Due soon', 'searchQuery': '+DUE'},
        ]),
      });
    });

    Future<void> choose(WidgetTester tester, String row, String option) async {
      await tester.tap(find.text(row));
      await tester.pumpAndSettle();
      await tester.tap(find.text(option).last);
      await tester.pumpAndSettle();
    }

    testWidgets('quick add keeps the chosen profile and context', (
      tester,
    ) async {
      mockChannel({
        'getSetup': {'isTaskList': false},
      });
      await tester.pumpWidget(
        MaterialApp(theme: testTheme(), home: const WidgetConfigPage()),
      );
      await tester.pumpAndSettle();

      expect(find.text('Name p1'), findsOneWidget);
      expect(find.text('Filter'), findsNothing);
      await choose(tester, 'Profile', 'Name p2');
      await choose(tester, 'Context', 'Work');
      await tester.tap(find.text('Save widget'));
      await tester.pump();

      final saved = calls.singleWhere((c) => c.method == 'finishSetup');
      final config = HomeWidgetConfig.fromJson(
        jsonDecode(saved.arguments['config'] as String) as Map<String, dynamic>,
      );
      expect(config.profileId, 'p2');
      expect(config.title, 'Work');
      expect(config.writeQuery, 'project:work +w');
      expect(saved.arguments, isNot(contains('snapshot')));
    });

    testWidgets('a list offers the filtering tabs and earlier choices', (
      tester,
    ) async {
      mockChannel({
        'getSetup': {
          'isTaskList': true,
          'config': jsonEncode(
            const HomeWidgetConfig(
              isTaskList: true,
              profileId: 'p2',
              title: 'x',
              contextId: 'c',
              tabId: 'due',
            ).toJson(),
          ),
        },
      });
      await tester.pumpWidget(
        MaterialApp(theme: testTheme(), home: const WidgetConfigPage()),
      );
      await tester.pumpAndSettle();

      expect(find.text('Name p2'), findsOneWidget);
      expect(find.text('Work'), findsOneWidget);
      expect(find.text('Due soon'), findsOneWidget);

      await tester.tap(find.text('Filter'));
      await tester.pumpAndSettle();
      expect(find.text('All tasks'), findsOneWidget);
      expect(find.text('Everything'), findsNothing);
    });
  });
}
