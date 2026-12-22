import 'package:feedbackform/screens/feedback.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Feedback;

FilledButton _sendButton(WidgetTester tester) =>
    tester.widget<FilledButton>(find.widgetWithText(FilledButton, 'Send'));

void main() {
  testWidgets('Send is disabled until a rating is picked', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Feedback(
          send: ({required rating, required comment}) async {},
        ),
      ),
    );

    expect(_sendButton(tester).onPressed, isNull);

    await tester.tap(find.text('4'));
    await tester.pump();

    expect(find.text('Your rating: 4'), findsOneWidget);
    expect(_sendButton(tester).onPressed, isNotNull);
  });

  testWidgets('shows the five rating buttons and the placeholder', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Feedback(
          send: ({required rating, required comment}) async {},
        ),
      ),
    );

    for (final label in ['1', '2', '3', '4', '5']) {
      expect(find.text(label), findsOneWidget);
    }
    expect(find.text('Tell us more'), findsOneWidget);
  });

  testWidgets('sends rating and comment, then shows thanks', (tester) async {
    int? sentRating;
    String? sentComment;

    await tester.pumpWidget(
      MaterialApp(
        home: Feedback(
          send: ({required rating, required comment}) async {
            sentRating = rating;
            sentComment = comment;
          },
        ),
      ),
    );

    await tester.tap(find.text('4'));
    await tester.enterText(find.byType(TextField), 'Great app');
    await tester.pump();
    await tester.tap(find.text('Send'));
    await tester.pumpAndSettle();

    expect(sentRating, 4);
    expect(sentComment, 'Great app');
    expect(find.text('Thanks for your feedback!'), findsOneWidget);
    expect(find.byType(TextField), findsNothing);
    expect(find.text('Send'), findsNothing);
  });

  testWidgets('keeps the form and shows an error when sending fails', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Feedback(
          send: ({required rating, required comment}) async {
            throw Exception('offline');
          },
        ),
      ),
    );

    await tester.tap(find.text('2'));
    await tester.pump();
    await tester.tap(find.text('Send'));
    await tester.pumpAndSettle();

    expect(find.text("Couldn't send. Try again."), findsOneWidget);
    expect(find.text('Your rating: 2'), findsOneWidget);
    expect(find.byType(TextField), findsOneWidget);
    expect(find.text('Thanks for your feedback!'), findsNothing);
  });
}
