import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'package:storednotes/main.dart';

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  testWidgets('starts empty, saves newest first, and deletes by swiping', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(const MyApp());
    await tester.pumpAndSettle();

    expect(find.text('No notes yet'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'First');
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();
    expect(find.text('1 note'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'Second');
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();
    expect(find.text('2 notes'), findsOneWidget);

    // Newest note is at the top of the list.
    final firstTile = find.byType(ListTile).first;
    expect(
      find.descendant(of: firstTile, matching: find.text('Second')),
      findsOneWidget,
    );

    await tester.drag(find.text('Second'), const Offset(-500, 0));
    await tester.pumpAndSettle();
    expect(find.text('Second'), findsNothing);
    expect(find.text('1 note'), findsOneWidget);
  });

  testWidgets('notes persist across app restarts', (
    WidgetTester tester,
  ) async {
    SharedPreferences.setMockInitialValues({
      'notes': '[{"id":1,"text":"Saved earlier"}]',
    });

    await tester.pumpWidget(const MyApp());
    await tester.pumpAndSettle();

    expect(find.text('Saved earlier'), findsOneWidget);
    expect(find.text('1 note'), findsOneWidget);
  });
}
