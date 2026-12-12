import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/services/task_filter_service.dart';
import 'package:taskdroid/src/rust/api.dart';

TaskView _task({List<String> tags = const [], String? project}) {
  return TaskView(
    uuid: 'uuid-1',
    description: 'task',
    status: TaskStatus.pending,
    project: project,
    priority: null,
    tags: tags,
    entry: '2026-01-01T00:00:00Z',
    modified: '2026-01-01T00:00:00Z',
    due: null,
    wait: null,
    start: null,
    end: null,
    scheduled: null,
    until: null,
    depends: const [],
    recurrence: null,
    annotations: const [],
    udas: const [],
    urgency: 1.0,
    isActive: false,
    isBlocked: false,
    isBlocking: false,
    isWaiting: false,
    parentUuid: null,
    recurrenceIndex: null,
    isRecurringTemplate: false,
    isRecurringInstance: false,
    seriesRootUuid: null,
  );
}

void main() {
  late TaskFilterService service;

  setUp(() => service = TaskFilterService());

  group('buildFilterQuery', () {
    test('is empty with no filters', () {
      expect(service.buildFilterQuery(), '');
    });

    test('AND mode lists each term, excludes follow, search last', () {
      service.setTagFilters(
        include: {'home', 'a b'},
        exclude: {'junk'},
        mode: FilterMatchMode.and,
      );
      service.setProjectFilters(
        include: {'work'},
        exclude: {'x:y'},
        mode: FilterMatchMode.and,
      );
      service.setSearchQuery('  due:today ');
      expect(
        service.buildFilterQuery(),
        '+home +"a b" -junk project:work -project:"x:y" due:today',
      );
    });

    test('OR mode groups the included terms', () {
      service.setTagFilters(
        include: {'a', 'b'},
        exclude: {},
        mode: FilterMatchMode.or,
      );
      service.setProjectFilters(
        include: {'p', 'q'},
        exclude: {'r'},
        mode: FilterMatchMode.or,
      );
      expect(
        service.buildFilterQuery(),
        '(+a or +b) (project:p or project:q) -project:r',
      );
    });
  });

  group('toggles', () {
    test('toggleTag and toggleProject add then remove', () {
      service.toggleTag('t');
      service.toggleProject('p');
      expect(service.includeTags, {'t'});
      expect(service.includeProjects, {'p'});
      service.toggleTag('t');
      service.toggleProject('p');
      expect(service.includeTags, isEmpty);
      expect(service.includeProjects, isEmpty);
    });

    test('excluding drops the value from the include set', () {
      service.toggleTag('t');
      service.toggleProject('p');
      service.toggleExcludedTag('t');
      service.toggleExcludedProject('p');
      expect(service.excludeTags, {'t'});
      expect(service.includeTags, isEmpty);
      expect(service.excludeProjects, {'p'});
      expect(service.includeProjects, isEmpty);
    });

    test('un-excluding leaves the include set alone', () {
      service.toggleExcludedTag('t');
      service.toggleTag('t');
      service.toggleExcludedTag('t');
      expect(service.excludeTags, isEmpty);
      expect(service.includeTags, {'t'});
    });

    test('every toggle replaces the sets with new instances', () {
      final tags = service.includeTags;
      final excludedTags = service.excludeTags;
      final projects = service.includeProjects;
      final excludedProjects = service.excludeProjects;
      service.toggleExcludedTag('t');
      service.toggleExcludedProject('p');
      expect(identical(service.includeTags, tags), isFalse);
      expect(identical(service.excludeTags, excludedTags), isFalse);
      expect(identical(service.includeProjects, projects), isFalse);
      expect(identical(service.excludeProjects, excludedProjects), isFalse);
    });
  });

  group('matchesTaskFilters', () {
    final now = DateTime.utc(2026);

    test('tags match case-insensitively', () {
      service.toggleTag('Home');
      expect(service.matchesTaskFilters(_task(tags: ['HOME']), now), isTrue);
    });

    test('projects match by hierarchy prefix, not substring', () {
      service.toggleProject('Work');
      expect(
        service.matchesTaskFilters(_task(project: 'work.email'), now),
        isTrue,
      );
      expect(
        service.matchesTaskFilters(_task(project: 'workshop'), now),
        isFalse,
      );
    });

    test('an included project needs a non-empty task project', () {
      service.toggleProject('');
      expect(service.matchesTaskFilters(_task(project: ''), now), isFalse);
      expect(service.matchesTaskFilters(_task(), now), isFalse);
    });

    test('an excluded project hides sub-projects but not no-project', () {
      service.toggleExcludedProject('work');
      expect(
        service.matchesTaskFilters(_task(project: 'Work.email'), now),
        isFalse,
      );
      expect(service.matchesTaskFilters(_task(), now), isTrue);
    });

    test('excluding the empty project hides an empty-project task', () {
      service.toggleExcludedProject('');
      expect(service.matchesTaskFilters(_task(project: ''), now), isFalse);
      expect(service.matchesTaskFilters(_task(), now), isTrue);
    });
  });
}
