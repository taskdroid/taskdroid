import 'dart:convert';

import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/models/profile.dart';
import 'package:taskdroid/providers/app_state.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/services/profile_storage.dart';
import 'package:taskdroid/views/onboarding.dart';

import 'test_theme.dart';

const _duplicate = 'A profile with this name already exists';

Future<AppState> _pumpOnboarding(WidgetTester tester) async {
  final appState = AppState();
  final profileState = ProfileState();
  // Profiles load from secure storage asynchronously; wait so the name
  // validator sees them.
  await tester.runAsync(() async {
    for (var i = 0; !profileState.isLoaded; i++) {
      if (i == 400) fail('profiles did not load within 2 s');
      await Future<void>.delayed(const Duration(milliseconds: 5));
    }
  });
  await tester.pumpWidget(
    MultiProvider(
      providers: [
        ChangeNotifierProvider<AppState>.value(value: appState),
        ChangeNotifierProvider<ProfileState>.value(value: profileState),
      ],
      child: MaterialApp(
        theme: testTheme(),
        home: Scaffold(body: OnboardingPage(onComplete: () {})),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return appState;
}

Future<void> _enterNameAndNext(WidgetTester tester, String name) async {
  await tester.enterText(find.byType(TextFormField), name);
  await tester.tap(find.text('Next'));
  await tester.pumpAndSettle();
}

bool _backVisible(WidgetTester tester) => tester
    .widget<Visibility>(
      find.ancestor(
        of: find.text('Back', skipOffstage: false),
        matching: find.byType(Visibility),
      ),
    )
    .visible;

void main() {
  setUp(() {
    // A custom storage path keeps the profile-folder migration that runs
    // when profiles load away from the path_provider plugin.
    SharedPreferences.setMockInitialValues({
      'global_storage_path': '/nonexistent/taskdroid-test',
    });
    FlutterSecureStorage.setMockInitialValues({});
  });

  testWidgets('an empty name is rejected and stays on step 1', (tester) async {
    await _pumpOnboarding(tester);

    await _enterNameAndNext(tester, '');

    expect(find.text('Please enter a profile name'), findsOneWidget);
    expect(find.text('What should we call you?'), findsOneWidget);
    expect(_backVisible(tester), isFalse);
  });

  testWidgets(
    'names that match or share a folder with a profile are rejected',
    (tester) async {
      // 'Home:Office' and 'Home/Office' are different names that sanitise to
      // the same folder.
      expect(
        sanitizeProfileName('Home:Office'),
        sanitizeProfileName('Home/Office'),
      );
      final profiles = [
        Profile(id: 'p1', name: 'Work', uuid: '', secret: '', serverUrl: ''),
        Profile(
          id: 'p2',
          name: 'Home/Office',
          uuid: '',
          secret: '',
          serverUrl: '',
        ),
      ];
      FlutterSecureStorage.setMockInitialValues({
        'taskwarrior_profiles': jsonEncode(
          profiles.map((p) => p.toJson()).toList(),
        ),
      });
      await _pumpOnboarding(tester);

      await _enterNameAndNext(tester, 'work');
      expect(find.text(_duplicate), findsOneWidget);

      await _enterNameAndNext(tester, 'Home:Office');
      expect(find.text(_duplicate), findsOneWidget);
      expect(find.text('What should we call you?'), findsOneWidget);
    },
  );

  testWidgets('a valid name reaches Welcome, where Back is visible', (
    tester,
  ) async {
    await _pumpOnboarding(tester);
    expect(_backVisible(tester), isFalse);

    await _enterNameAndNext(tester, 'Personal');

    expect(find.text('Welcome to Taskdroid'), findsOneWidget);
    expect(_backVisible(tester), isTrue);
  });

  testWidgets('tapping Dark on the theme step sets the dark theme', (
    tester,
  ) async {
    final appState = await _pumpOnboarding(tester);

    await _enterNameAndNext(tester, 'Personal');
    await tester.tap(find.text('Next'));
    await tester.pumpAndSettle();
    expect(find.text('Choose your theme'), findsOneWidget);

    await tester.tap(find.text('Dark'));
    await tester.pumpAndSettle();

    expect(appState.isDarkTheme, isTrue);
  });

  testWidgets('a dark system theme is applied before anything is picked', (
    tester,
  ) async {
    tester.platformDispatcher.platformBrightnessTestValue = Brightness.dark;
    addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);

    final appState = await _pumpOnboarding(tester);
    expect(appState.isDarkTheme, isTrue);

    // A saved choice wins over the system.
    SharedPreferences.setMockInitialValues({'dark_theme_enabled': false});
    final saved = AppState();
    await tester.runAsync(() async {
      for (var i = 0; !saved.isLoaded; i++) {
        if (i == 400) fail('preferences did not load within 2 s');
        await Future<void>.delayed(const Duration(milliseconds: 5));
      }
    });
    expect(saved.isDarkTheme, isFalse);
  });
}
