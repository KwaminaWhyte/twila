import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:signupvalidation/main.dart';

void main() {
  testWidgets('shows no errors before the first tap', (tester) async {
    await tester.pumpWidget(const MyApp());

    expect(find.text('Enter your name'), findsNothing);
    expect(find.text('Enter a valid email'), findsNothing);
    expect(find.text('Use at least 8 characters'), findsNothing);
  });

  testWidgets('shows validation errors under each field on tap', (tester) async {
    await tester.pumpWidget(const MyApp());

    await tester.tap(find.text('Create account'));
    await tester.pump();

    expect(find.text('Enter your name'), findsOneWidget);
    expect(find.text('Enter a valid email'), findsOneWidget);
    expect(find.text('Use at least 8 characters'), findsOneWidget);
    expect(find.text('Welcome, '), findsNothing);
  });

  testWidgets('opens Welcome with the typed name when all fields are valid',
      (tester) async {
    await tester.pumpWidget(const MyApp());

    await tester.enterText(find.widgetWithText(TextField, 'Name'), 'Ama');
    await tester.enterText(
        find.widgetWithText(TextField, 'Email'), 'ama@example.com');
    await tester.enterText(
        find.widgetWithText(TextField, 'Password'), 'secret123');

    await tester.tap(find.text('Create account'));
    await tester.pumpAndSettle();

    expect(find.text('Welcome, Ama!'), findsOneWidget);
  });
}
