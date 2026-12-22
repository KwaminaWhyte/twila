import 'package:flutter_test/flutter_test.dart';

import 'package:backtostart/main.dart';

void main() {
  testWidgets('Back to shop returns to Basket and clears the flow',
      (WidgetTester tester) async {
    await tester.pumpWidget(const MyApp());

    expect(find.text('Your basket'), findsOneWidget);

    await tester.tap(find.text('Checkout'));
    await tester.pumpAndSettle();
    expect(find.text('Pay GHS 50'), findsOneWidget);

    await tester.tap(find.text('Pay now'));
    await tester.pumpAndSettle();
    expect(find.text('Order placed'), findsOneWidget);

    await tester.tap(find.text('Back to shop'));
    await tester.pumpAndSettle();

    expect(find.text('Your basket'), findsOneWidget);
    expect(find.text('Pay GHS 50'), findsNothing);
    expect(find.text('Order placed'), findsNothing);
    expect(find.text('Back to shop'), findsNothing);
  });
}
