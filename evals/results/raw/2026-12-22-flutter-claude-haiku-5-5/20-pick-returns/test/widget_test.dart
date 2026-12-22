import 'package:flutter_test/flutter_test.dart';

import 'package:pickreturns/main.dart';

void main() {
  testWidgets('Choosing a country shows it on the Shipping screen', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(const MyApp());

    expect(find.text('Country: not chosen'), findsOneWidget);

    await tester.tap(find.text('Choose country'));
    await tester.pumpAndSettle();

    expect(find.text('Ghana'), findsOneWidget);
    expect(find.text('Nigeria'), findsOneWidget);
    expect(find.text('Kenya'), findsOneWidget);
    expect(find.text('South Africa'), findsOneWidget);

    await tester.tap(find.text('Kenya'));
    await tester.pumpAndSettle();

    expect(find.text('Ghana'), findsNothing);
    expect(find.text('Country: Kenya'), findsOneWidget);
    expect(find.text('Country: not chosen'), findsNothing);
  });
}
