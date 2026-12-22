import 'package:flutter_test/flutter_test.dart';

import 'package:quiz/main.dart';

void main() {
  testWidgets('quiz runs through to score and play again resets', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(const MyApp());

    // Question 1: wrong answer.
    expect(find.text('What is the capital of Ghana?'), findsOneWidget);
    await tester.tap(find.text('Kumasi'));
    await tester.pump();
    expect(find.text('Not quite: the answer is Accra'), findsOneWidget);
    expect(find.text('Next question'), findsOneWidget);
    // Answers are locked after a tap.
    await tester.tap(find.text('Accra'));
    await tester.pump();
    expect(find.text('Correct!'), findsNothing);
    await tester.tap(find.text('Next question'));
    await tester.pump();

    // Question 2: correct answer.
    expect(find.text('How many days are in a week?'), findsOneWidget);
    await tester.tap(find.text('7'));
    await tester.pump();
    expect(find.text('Correct!'), findsOneWidget);
    await tester.tap(find.text('Next question'));
    await tester.pump();

    // Question 3: last question, correct answer.
    expect(find.text('Which is a primary colour?'), findsOneWidget);
    await tester.tap(find.text('Red'));
    await tester.pump();
    expect(find.text('Correct!'), findsOneWidget);
    expect(find.text('See score'), findsOneWidget);
    await tester.tap(find.text('See score'));
    await tester.pump();

    expect(find.text('You got 2 of 3'), findsOneWidget);
    await tester.tap(find.text('Play again'));
    await tester.pump();

    // Back at the start with a fresh score.
    expect(find.text('What is the capital of Ghana?'), findsOneWidget);
    expect(find.text('Correct!'), findsNothing);
  });
}
