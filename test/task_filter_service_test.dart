import 'package:flutter_test/flutter_test.dart';
import 'package:taskdroid/models/filter_tab.dart';
import 'package:taskdroid/services/task_filter_service.dart';

import 'test_task.dart';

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

  group('a search with "or" next to other filters', () {
    String queryFor(String search) {
      service.setTagFilters(
        include: {'home'},
        exclude: {},
        mode: FilterMatchMode.and,
      );
      service.setSearchQuery(search);
      return service.buildFilterQuery();
    }

    test('is grouped, so the filters apply to all of it', () {
      expect(queryFor('a or b'), '+home (a or b)');
      expect(queryFor('a || b'), '+home (a || b)');
      expect(queryFor('(a b) or c'), '+home ((a b) or c)');
    });

    test('has an open quote closed first', () {
      expect(queryFor("a or mom's"), "+home (a or mom's')");
    });

    test('is left alone when it needs no group or is unfinished', () {
      for (final search in ['a b', '(a or b)', 'order', 'a or', 'a or (b']) {
        expect(queryFor(search), '+home $search');
      }
    });

    test('is left alone without other filters', () {
      service.setSearchQuery('a or b');
      expect(service.buildFilterQuery(), 'a or b');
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
      expect(service.matchesTaskFilters(makeTask(tags: ['HOME']), now), isTrue);
    });

    test('AND/OR tag and project modes and combined exclude precedence', () {
      service.toggleTag('home');
      service.toggleTag('work');
      expect(
        service.matchesTaskFilters(makeTask(tags: ['home', 'work']), now),
        isTrue,
      );
      expect(
        service.matchesTaskFilters(makeTask(tags: ['home']), now),
        isFalse,
      );

      service.setTagFilters(
        include: {'home', 'work'},
        exclude: {},
        mode: FilterMatchMode.or,
      );
      expect(
        service.matchesTaskFilters(makeTask(tags: ['work']), now),
        isTrue,
      );
      expect(
        service.matchesTaskFilters(makeTask(tags: ['urgent']), now),
        isFalse,
      );

      service.toggleExcludedTag('work');
      expect(
        service.matchesTaskFilters(makeTask(tags: ['work']), now),
        isFalse,
      );

      service.setTagFilters(
        include: {'home'},
        exclude: {},
        mode: FilterMatchMode.and,
      );
      service.setProjectFilters(
        include: {'work', 'personal'},
        exclude: {},
        mode: FilterMatchMode.or,
      );
      expect(
        service.matchesTaskFilters(
          makeTask(tags: ['home'], project: 'personal'),
          now,
        ),
        isTrue,
      );
      expect(
        service.matchesTaskFilters(
          makeTask(tags: ['home'], project: 'other'),
          now,
        ),
        isFalse,
      );
    });

    test('projects match by hierarchy prefix, not substring', () {
      service.toggleProject('Work');
      expect(
        service.matchesTaskFilters(makeTask(project: 'work.email'), now),
        isTrue,
      );
      expect(
        service.matchesTaskFilters(makeTask(project: 'workshop'), now),
        isFalse,
      );
    });

    test('an included project needs a non-empty task project', () {
      service.toggleProject('');
      expect(service.matchesTaskFilters(makeTask(project: ''), now), isFalse);
      expect(service.matchesTaskFilters(makeTask(), now), isFalse);
    });

    test('an excluded project hides sub-projects but not no-project', () {
      service.toggleExcludedProject('work');
      expect(
        service.matchesTaskFilters(makeTask(project: 'Work.email'), now),
        isFalse,
      );
      expect(service.matchesTaskFilters(makeTask(), now), isTrue);
    });

    test('excluding the empty project hides an empty-project task', () {
      service.toggleExcludedProject('');
      expect(service.matchesTaskFilters(makeTask(project: ''), now), isFalse);
      expect(service.matchesTaskFilters(makeTask(), now), isTrue);
    });
  });
}
