import 'package:accessibleform/screens/contact_us.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Future<void> _pumpScreen(WidgetTester tester) {
  return tester.pumpWidget(const MaterialApp(home: ContactUs()));
}

void main() {
  testWidgets('shows both errors when Send is tapped with empty fields', (
    tester,
  ) async {
    await _pumpScreen(tester);

    await tester.tap(find.text('Send'));
    await tester.pump();

    expect(find.text('Enter a valid email'), findsOneWidget);
    expect(find.text('Write a message'), findsOneWidget);
    expect(find.text('Message sent'), findsNothing);
  });

  testWidgets('email error is merged with the email field for screen readers', (
    tester,
  ) async {
    final SemanticsHandle handle = tester.ensureSemantics();
    await _pumpScreen(tester);

    await tester.enterText(find.byType(TextField).first, 'not-an-email');
    await tester.tap(find.text('Send'));
    await tester.pump();

    expect(
      find.bySemanticsLabel(RegExp('Your email.*Enter a valid email', dotAll: true)),
      findsOneWidget,
    );
    handle.dispose();
  });

  testWidgets('message error is merged with the message field for screen readers', (
    tester,
  ) async {
    final SemanticsHandle handle = tester.ensureSemantics();
    await _pumpScreen(tester);

    await tester.enterText(find.byType(TextField).first, 'a@b.com');
    await tester.tap(find.text('Send'));
    await tester.pump();

    expect(
      find.bySemanticsLabel(RegExp('Message.*Write a message', dotAll: true)),
      findsOneWidget,
    );
    handle.dispose();
  });

  testWidgets('Send button has the support team hint', (tester) async {
    final SemanticsHandle handle = tester.ensureSemantics();
    await _pumpScreen(tester);

    expect(
      find.byWidgetPredicate(
        (widget) =>
            widget is Semantics &&
            widget.properties.hint == 'Sends your message to our support team',
      ),
      findsOneWidget,
    );
    handle.dispose();
  });

  testWidgets('shows Message sent when both fields are valid', (tester) async {
    await _pumpScreen(tester);

    await tester.enterText(find.byType(TextField).at(0), 'jane@example.com');
    await tester.enterText(find.byType(TextField).at(1), 'Hello there');
    await tester.tap(find.text('Send'));
    await tester.pump();

    expect(find.text('Message sent'), findsOneWidget);
    expect(find.text('Enter a valid email'), findsNothing);
    expect(find.text('Write a message'), findsNothing);
  });
}
