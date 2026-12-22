import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:progressring/main.dart';

void main() {
  testWidgets('Steps starts at 3,000 and counts up to the goal', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(const MyApp());

    expect(find.text('3,000 of 10,000 steps'), findsOneWidget);
    expect(find.text('Goal reached!'), findsNothing);

    final button = find.widgetWithText(FilledButton, 'Add 1,000 steps');

    await tester.tap(button);
    await tester.pumpAndSettle();
    expect(find.text('4,000 of 10,000 steps'), findsOneWidget);

    // Six more taps reach the 10,000 goal.
    for (var i = 0; i < 6; i++) {
      await tester.tap(button);
      await tester.pumpAndSettle();
    }

    expect(find.text('10,000 of 10,000 steps'), findsOneWidget);
    expect(find.text('Goal reached!'), findsOneWidget);
    expect(tester.widget<FilledButton>(button).onPressed, isNull);
  });

  testWidgets('Steps never exceeds the goal', (WidgetTester tester) async {
    await tester.pumpWidget(const MyApp());

    final button = find.widgetWithText(FilledButton, 'Add 1,000 steps');
    for (var i = 0; i < 10; i++) {
      final onPressed = tester.widget<FilledButton>(button).onPressed;
      if (onPressed != null) {
        await tester.tap(button);
        await tester.pumpAndSettle();
      }
    }

    expect(find.text('10,000 of 10,000 steps'), findsOneWidget);
    expect(find.textContaining('10,001'), findsNothing);
  });
}
