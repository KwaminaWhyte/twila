import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:swipecards/screens/swipe_deck.dart';

void main() {
  Future<void> pumpDeck(WidgetTester tester) async {
    await tester.pumpWidget(
      const MaterialApp(home: SwipeDeck()),
    );
  }

  testWidgets('shows the first card', (tester) async {
    await pumpDeck(tester);

    expect(find.text('Kente scarf'), findsOneWidget);
    expect(find.text('Shea butter'), findsNothing);
  });

  testWidgets('dragging right past 100 likes the card', (tester) async {
    await pumpDeck(tester);

    await tester.drag(find.text('Kente scarf'), const Offset(150, 0));
    await tester.pumpAndSettle();

    expect(find.text('Liked Kente scarf'), findsOneWidget);
    expect(find.text('Shea butter'), findsOneWidget);
  });

  testWidgets('dragging left past 100 skips the card', (tester) async {
    await pumpDeck(tester);

    await tester.drag(find.text('Kente scarf'), const Offset(-150, 0));
    await tester.pumpAndSettle();

    expect(find.text('Skipped Kente scarf'), findsOneWidget);
    expect(find.text('Shea butter'), findsOneWidget);
  });

  testWidgets('a short drag springs back and does nothing', (tester) async {
    await pumpDeck(tester);

    await tester.drag(find.text('Kente scarf'), const Offset(60, 0));
    await tester.pumpAndSettle();

    expect(find.text('Kente scarf'), findsOneWidget);
    expect(find.text('Shea butter'), findsNothing);
    expect(find.textContaining('Liked'), findsNothing);
    expect(find.textContaining('Skipped'), findsNothing);
  });

  testWidgets('after the last card shows the end message', (tester) async {
    await pumpDeck(tester);

    await tester.drag(find.text('Kente scarf'), const Offset(150, 0));
    await tester.pumpAndSettle();
    await tester.drag(find.text('Shea butter'), const Offset(-150, 0));
    await tester.pumpAndSettle();
    await tester.drag(find.text('Cocoa powder'), const Offset(150, 0));
    await tester.pumpAndSettle();

    expect(find.text("That's all for today"), findsOneWidget);
    expect(find.text('Cocoa powder'), findsNothing);
    expect(find.text('Liked Cocoa powder'), findsOneWidget);
  });
}
