import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:addressform/screens/address_form.dart';

Future<void> _pumpForm(WidgetTester tester) async {
  await tester.pumpWidget(const MaterialApp(home: AddressForm()));
}

Future<void> _tapSave(WidgetTester tester) async {
  await tester.tap(find.text('Save address'));
  await tester.pump();
}

void main() {
  testWidgets('shows both messages when fields are empty', (tester) async {
    await _pumpForm(tester);
    await _tapSave(tester);

    expect(find.text('Enter your full name'), findsOneWidget);
    expect(find.text('Enter a 10-digit phone number'), findsOneWidget);
    expect(find.textContaining('Deliver to'), findsNothing);
  });

  testWidgets('rejects a phone number that is not exactly 10 digits', (
    tester,
  ) async {
    await _pumpForm(tester);
    await tester.enterText(find.widgetWithText(TextFormField, 'Full name'),
        'Ama Mensah');
    await tester.enterText(
        find.widgetWithText(TextFormField, 'Phone'), '024412345');
    await _tapSave(tester);

    expect(find.text('Enter your full name'), findsNothing);
    expect(find.text('Enter a 10-digit phone number'), findsOneWidget);
    expect(find.textContaining('Deliver to'), findsNothing);
  });

  testWidgets('shows a summary line when both fields are valid',
      (tester) async {
    await _pumpForm(tester);
    await tester.enterText(
        find.widgetWithText(TextFormField, 'Full name'), 'Ama Mensah');
    await tester.enterText(
        find.widgetWithText(TextFormField, 'Phone'), '0244123456');

    // Pick Kumasi from the city dropdown.
    await tester.tap(find.text('Accra'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Kumasi').last);
    await tester.pumpAndSettle();

    await _tapSave(tester);

    expect(find.text('Enter your full name'), findsNothing);
    expect(find.text('Enter a 10-digit phone number'), findsNothing);
    expect(find.text('Deliver to Ama Mensah, Kumasi, 0244123456'),
        findsOneWidget);
  });
}
