import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'package:catchgame/screens/game_menu.dart';
import 'package:catchgame/screens/game_over.dart';

void main() {
  testWidgets('menu shows title, best score and Play', (tester) async {
    SharedPreferences.setMockInitialValues({});
    await tester.pumpWidget(const MaterialApp(home: GameMenu()));
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    await tester.pump();

    expect(find.text('Catch'), findsOneWidget);
    expect(find.text('Best: 0'), findsOneWidget);
    expect(find.text('Play'), findsOneWidget);
  });

  testWidgets('menu shows the saved best score', (tester) async {
    SharedPreferences.setMockInitialValues({'best_score': 4});
    await tester.pumpWidget(const MaterialApp(home: GameMenu()));
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 20)));
    await tester.pump();

    expect(find.text('Best: 4'), findsOneWidget);
  });

  testWidgets('Play starts the game and shows the score', (tester) async {
    SharedPreferences.setMockInitialValues({});
    await tester.pumpWidget(const MaterialApp(home: GameMenu()));
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    await tester.pump();

    await tester.tap(find.text('Play'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    expect(find.text('Score: 0'), findsOneWidget);
  });

  testWidgets('three missed fruit ends the game and opens game over',
      (tester) async {
    SharedPreferences.setMockInitialValues({});
    await tester.pumpWidget(const MaterialApp(home: GameMenu()));
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    await tester.pump();

    await tester.tap(find.text('Play'));
    await tester.pump();

    // Let the game run (the basket never moves, so most fruit is missed).
    for (var i = 0; i < 2000 && find.text('Play again').evaluate().isEmpty; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }

    expect(find.text('Play again'), findsOneWidget);
    expect(find.byType(GameOver), findsOneWidget);
  });

  testWidgets('game over shows score and New best when it beats the best',
      (tester) async {
    SharedPreferences.setMockInitialValues({'best_score': 3});
    await tester.pumpWidget(const MaterialApp(home: GameOver(score: 7)));
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 20)));
    await tester.pump();

    expect(find.text('Score: 7'), findsOneWidget);
    expect(find.text('New best!'), findsOneWidget);
    expect(find.text('Play again'), findsOneWidget);
    expect(find.text('Menu'), findsOneWidget);

    final prefs = await tester.runAsync(SharedPreferences.getInstance);
    expect(prefs!.getInt('best_score'), 7);
  });

  testWidgets('game over hides New best when it does not beat the best',
      (tester) async {
    SharedPreferences.setMockInitialValues({'best_score': 9});
    await tester.pumpWidget(const MaterialApp(home: GameOver(score: 2)));
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 20)));
    await tester.pump();

    expect(find.text('Score: 2'), findsOneWidget);
    expect(find.text('New best!'), findsNothing);
  });
}
