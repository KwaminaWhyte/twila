import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:tabbar/main.dart';

void main() {
  testWidgets('Tabs switch and Open profile goes to Profile', (tester) async {
    await tester.pumpWidget(const MyApp());

    // Home is the first screen.
    expect(find.text('Good morning'), findsOneWidget);
    expect(find.text('Open profile'), findsOneWidget);

    // Search tab.
    await tester.tap(find.text('Search'));
    await tester.pumpAndSettle();
    expect(find.text('Search anything'), findsOneWidget);

    // Back to Home, then use the button to jump to Profile.
    await tester.tap(find.text('Home'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Open profile'));
    await tester.pumpAndSettle();

    final navBar = tester.widget<NavigationBar>(find.byType(NavigationBar));
    expect(navBar.selectedIndex, 2);
    expect(find.text('Your profile'), findsOneWidget);
  });
}
