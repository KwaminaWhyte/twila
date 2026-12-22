import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:profilefollow/screens/profile.dart';

/// Pumps the Profile screen and clears the expected photo-load error.
///
/// The test environment answers every HTTP request with status 400, so the
/// picsum photo fails to load. That error is not part of what these tests check.
Future<void> pumpProfile(WidgetTester tester) async {
  await tester.pumpWidget(const MaterialApp(home: Profile()));
  await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 100)));
  await tester.pump();
  tester.takeException();
}

void main() {
  testWidgets('Profile shows photo, name, role, followers and Follow button', (
    tester,
  ) async {
    await pumpProfile(tester);

    expect(find.text('Profile'), findsOneWidget);
    expect(
      find.byWidgetPredicate(
        (w) => w is Image && w.semanticLabel == 'Photo of Ama Mensah',
      ),
      findsOneWidget,
    );
    expect(find.text('Ama Mensah'), findsOneWidget);
    expect(find.text('Product designer in Accra'), findsOneWidget);
    expect(find.text('120 followers'), findsOneWidget);
    expect(find.text('Follow'), findsOneWidget);
    expect(find.text('Following'), findsNothing);
  });

  testWidgets('Tapping Follow and Following toggles state and count', (
    tester,
  ) async {
    await pumpProfile(tester);

    await tester.tap(find.text('Follow'));
    await tester.pump();

    expect(find.text('Following'), findsOneWidget);
    expect(find.text('Follow'), findsNothing);
    expect(find.text('121 followers'), findsOneWidget);
    expect(find.text('120 followers'), findsNothing);

    await tester.tap(find.text('Following'));
    await tester.pump();

    expect(find.text('Follow'), findsOneWidget);
    expect(find.text('Following'), findsNothing);
    expect(find.text('120 followers'), findsOneWidget);
  });
}
