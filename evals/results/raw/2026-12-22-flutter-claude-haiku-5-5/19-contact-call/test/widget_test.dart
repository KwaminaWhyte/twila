import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:contactcall/main.dart';

void main() {
  testWidgets('Contacts are listed A to Z', (WidgetTester tester) async {
    await tester.pumpWidget(const MyApp());

    expect(find.text('Contacts'), findsOneWidget);

    final names = tester
        .widgetList<Text>(find.byType(Text))
        .map((t) => t.data)
        .whereType<String>()
        .where((s) => s == 'Ama Mensah' || s == 'Efua Owusu' || s == 'Kofi Boateng')
        .toList();
    expect(names, ['Ama Mensah', 'Efua Owusu', 'Kofi Boateng']);
  });

  testWidgets('Tapping a contact opens its detail screen', (tester) async {
    await tester.pumpWidget(const MyApp());

    await tester.tap(find.text('Kofi Boateng'));
    await tester.pumpAndSettle();

    expect(find.text('0201234567'), findsOneWidget);
    expect(find.text('Call'), findsOneWidget);
    expect(find.text('Send a text'), findsOneWidget);
  });
}
