import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:savedpreferences/preferences_store.dart';
import 'package:savedpreferences/screens/preferences.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  testWidgets('starts with Metric and sound on when nothing is saved', (
    WidgetTester tester,
  ) async {
    SharedPreferences.setMockInitialValues({});
    await tester.pumpWidget(const MaterialApp(home: Preferences()));
    await tester.pumpAndSettle();

    expect(find.text('Metric'), findsOneWidget);
    expect(find.text('Distances in km'), findsOneWidget);
    expect(find.text('Sound is on'), findsOneWidget);
  });

  testWidgets('changing units and sound updates the screen and saves', (
    WidgetTester tester,
  ) async {
    SharedPreferences.setMockInitialValues({});
    await tester.pumpWidget(const MaterialApp(home: Preferences()));
    await tester.pumpAndSettle();

    await tester.tap(find.byType(DropdownButton<Units>));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Imperial').last);
    await tester.pumpAndSettle();

    await tester.tap(find.byType(SwitchListTile));
    await tester.pumpAndSettle();

    expect(find.text('Distances in miles'), findsOneWidget);
    expect(find.text('Sound is off'), findsOneWidget);

    final prefs = await SharedPreferences.getInstance();
    expect(prefs.getString('units'), 'imperial');
    expect(prefs.getBool('sound'), false);
  });

  testWidgets('saved choices are shown again after a restart', (
    WidgetTester tester,
  ) async {
    SharedPreferences.setMockInitialValues({
      'units': 'imperial',
      'sound': false,
    });
    await tester.pumpWidget(const MaterialApp(home: Preferences()));
    await tester.pumpAndSettle();

    expect(find.text('Imperial'), findsOneWidget);
    expect(find.text('Distances in miles'), findsOneWidget);
    expect(find.text('Sound is off'), findsOneWidget);
  });
}
