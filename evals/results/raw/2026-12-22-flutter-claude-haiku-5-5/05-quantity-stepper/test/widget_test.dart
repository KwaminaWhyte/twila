import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:quantitystepper/screens/product_detail.dart';

void main() {
  testWidgets('ProductDetail shows price, quantity, total and adds to cart',
      (WidgetTester tester) async {
    await tester.pumpWidget(const MaterialApp(home: ProductDetail()));

    expect(find.text('Kente scarf'), findsOneWidget);
    expect(find.text('Price: 120.00'), findsOneWidget);
    expect(find.text('Quantity: 1'), findsOneWidget);
    expect(find.text('Total: 120.00'), findsOneWidget);
    expect(find.text('Added 3 to cart'), findsNothing);

    // Increase to 3 scarves.
    await tester.tap(find.byIcon(Icons.add));
    await tester.pump();
    await tester.tap(find.byIcon(Icons.add));
    await tester.pump();

    expect(find.text('Quantity: 3'), findsOneWidget);
    expect(find.text('Total: 360.00'), findsOneWidget);

    await tester.tap(find.text('Add to cart'));
    await tester.pump();

    expect(find.text('Added 3 to cart'), findsOneWidget);
  });

  testWidgets('Quantity stays between 1 and 10', (WidgetTester tester) async {
    await tester.pumpWidget(const MaterialApp(home: ProductDetail()));

    // Going below 1 is not possible.
    await tester.tap(find.byIcon(Icons.remove));
    await tester.pump();
    expect(find.text('Quantity: 1'), findsOneWidget);

    // Going above 10 is not possible.
    for (var i = 0; i < 15; i++) {
      await tester.tap(find.byIcon(Icons.add));
      await tester.pump();
    }
    expect(find.text('Quantity: 10'), findsOneWidget);
    expect(find.text('Total: 1200.00'), findsOneWidget);
  });
}
