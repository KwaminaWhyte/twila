import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:tipcalculator/screens/tip_calculator.dart';

void main() {
  testWidgets('shows prompt until a valid bill is entered', (tester) async {
    await tester.pumpWidget(const MaterialApp(home: TipCalculator()));

    expect(find.text('Enter the bill amount'), findsOneWidget);
    expect(find.textContaining('Tip:'), findsNothing);

    await tester.enterText(find.byType(TextField), 'abc');
    await tester.pump();
    expect(find.text('Enter the bill amount'), findsOneWidget);
  });

  testWidgets('defaults to 15% and shows two-decimal results', (tester) async {
    await tester.pumpWidget(const MaterialApp(home: TipCalculator()));

    await tester.enterText(find.byType(TextField), '100');
    await tester.pump();

    expect(find.text('Enter the bill amount'), findsNothing);
    expect(find.text('Tip: 15.00'), findsOneWidget);
    expect(find.text('Total: 115.00'), findsOneWidget);
  });

  testWidgets('changing the tip percentage updates the results', (tester) async {
    await tester.pumpWidget(const MaterialApp(home: TipCalculator()));

    await tester.enterText(find.byType(TextField), '100');
    await tester.pump();

    await tester.tap(find.text('20%'));
    await tester.pump();
    expect(find.text('Tip: 20.00'), findsOneWidget);
    expect(find.text('Total: 120.00'), findsOneWidget);

    await tester.tap(find.text('10%'));
    await tester.pump();
    expect(find.text('Tip: 10.00'), findsOneWidget);
    expect(find.text('Total: 110.00'), findsOneWidget);
  });
}
