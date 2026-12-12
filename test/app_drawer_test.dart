import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:taskdroid/providers/profile_state.dart';
import 'package:taskdroid/widgets/app_drawer.dart';

import 'test_theme.dart';

class _PushObserver extends NavigatorObserver {
  int pushes = 0;

  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) {
    pushes++;
  }
}

final _scaffoldKey = GlobalKey<ScaffoldState>();

Future<_PushObserver> _pumpOpenDrawer(
  WidgetTester tester, {
  String currentRoute = '/',
}) async {
  final observer = _PushObserver();
  await tester.pumpWidget(
    ChangeNotifierProvider<ProfileState>(
      create: (_) => ProfileState(),
      child: MaterialApp(
        theme: testTheme(),
        navigatorObservers: [observer],
        routes: {
          '/settings': (_) => const Scaffold(body: Text('settings page')),
        },
        home: Scaffold(
          key: _scaffoldKey,
          drawer: AppDrawer(currentRoute: currentRoute),
          body: const SizedBox.expand(),
        ),
      ),
    ),
  );
  _scaffoldKey.currentState!.openDrawer();
  await tester.pumpAndSettle();
  return observer;
}

Color? _rowFill(WidgetTester tester, String label) {
  final box = tester.widget<DecoratedBox>(
    find
        .ancestor(of: find.text(label), matching: find.byType(DecoratedBox))
        .first,
  );
  return (box.decoration as ShapeDecoration).color;
}

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
    FlutterSecureStorage.setMockInitialValues({});
  });

  testWidgets('the current route is filled, the others are not', (
    tester,
  ) async {
    await _pumpOpenDrawer(tester, currentRoute: '/settings');
    final colorScheme = testTheme().colorScheme;

    expect(_rowFill(tester, 'Settings'), colorScheme.secondaryContainer);
    expect(_rowFill(tester, 'Home'), Colors.transparent);
  });

  testWidgets('tapping the current route only closes the drawer', (
    tester,
  ) async {
    final observer = await _pumpOpenDrawer(tester, currentRoute: '/settings');
    final pushesBefore = observer.pushes;

    await tester.tap(find.text('Settings'));
    await tester.pumpAndSettle();

    expect(_scaffoldKey.currentState!.isDrawerOpen, isFalse);
    expect(observer.pushes, pushesBefore);
    expect(find.text('settings page'), findsNothing);
  });
}
