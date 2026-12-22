import 'package:flutter_test/flutter_test.dart';
import 'package:onboarding/main.dart';

void main() {
  testWidgets('Onboarding walks through three pages to Home', (tester) async {
    await tester.pumpWidget(const MyApp());

    expect(find.text('Track your spending'), findsOneWidget);
    expect(find.text('1 of 3'), findsOneWidget);
    expect(find.text('Skip'), findsOneWidget);
    expect(find.text('Next'), findsOneWidget);

    await tester.tap(find.text('Next'));
    await tester.pumpAndSettle();
    expect(find.text('Set a budget'), findsOneWidget);
    expect(find.text('2 of 3'), findsOneWidget);
    expect(find.text('Skip'), findsOneWidget);

    await tester.tap(find.text('Next'));
    await tester.pumpAndSettle();
    expect(find.text('Save for goals'), findsOneWidget);
    expect(find.text('3 of 3'), findsOneWidget);
    expect(find.text('Skip'), findsNothing);
    expect(find.text('Next'), findsNothing);
    expect(find.text('Get started'), findsOneWidget);

    await tester.tap(find.text('Get started'));
    await tester.pumpAndSettle();
    expect(find.text("You're all set"), findsOneWidget);
    expect(find.text('Save for goals'), findsNothing);
  });

  testWidgets('Skip on page 1 goes straight to Home', (tester) async {
    await tester.pumpWidget(const MyApp());

    await tester.tap(find.text('Skip'));
    await tester.pumpAndSettle();
    expect(find.text("You're all set"), findsOneWidget);
  });

  testWidgets('Skip on page 2 goes straight to Home', (tester) async {
    await tester.pumpWidget(const MyApp());

    await tester.tap(find.text('Next'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Skip'));
    await tester.pumpAndSettle();
    expect(find.text("You're all set"), findsOneWidget);
  });
}
