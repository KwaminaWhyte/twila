import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:bookingwizard/main.dart';

void main() {
  testWidgets('Booking flow goes through three steps and confirms',
      (WidgetTester tester) async {
    await tester.pumpWidget(const MyApp());

    // Step 1: Next is disabled until a name is typed.
    expect(find.text('Step 1 of 3'), findsOneWidget);
    expect(find.text('Your name'), findsOneWidget);
    expect(_button(tester, 'Next').onPressed, isNull);

    await tester.enterText(find.byType(TextField), 'Ama');
    await tester.pump();
    expect(_button(tester, 'Next').onPressed, isNotNull);

    await tester.tap(find.text('Next'));
    await tester.pump();

    // Step 2: Next is disabled until a day is picked.
    expect(find.text('Step 2 of 3'), findsOneWidget);
    expect(find.text('Mon'), findsOneWidget);
    expect(find.text('Tue'), findsOneWidget);
    expect(find.text('Wed'), findsOneWidget);
    expect(_button(tester, 'Next').onPressed, isNull);

    await tester.tap(find.text('Tue'));
    await tester.pump();
    expect(_button(tester, 'Next').onPressed, isNotNull);

    await tester.tap(find.text('Next'));
    await tester.pump();

    // Step 3: summary, with Confirm instead of Next.
    expect(find.text('Step 3 of 3'), findsOneWidget);
    expect(find.text('Ama on Tue'), findsOneWidget);
    expect(find.text('Next'), findsNothing);

    // Back keeps the entered values.
    await tester.tap(find.text('Back'));
    await tester.pump();
    expect(find.text('Step 2 of 3'), findsOneWidget);
    await tester.tap(find.text('Back'));
    await tester.pump();
    expect(find.text('Step 1 of 3'), findsOneWidget);
    expect(find.text('Ama'), findsOneWidget);

    await tester.tap(find.text('Next'));
    await tester.pump();
    await tester.tap(find.text('Next'));
    await tester.pump();
    expect(find.text('Ama on Tue'), findsOneWidget);

    await tester.tap(find.text('Confirm'));
    await tester.pump();
    expect(find.text('Booked!'), findsOneWidget);
  });
}

FilledButton _button(WidgetTester tester, String label) {
  return tester.widget<FilledButton>(
    find.ancestor(of: find.text(label), matching: find.byType(FilledButton)),
  );
}
