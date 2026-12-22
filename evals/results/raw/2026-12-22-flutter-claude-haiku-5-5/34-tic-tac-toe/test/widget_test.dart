import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:tictactoe/screens/tic_tac_toe.dart';

Future<void> _pump(WidgetTester tester) async {
  await tester.pumpWidget(const MaterialApp(home: TicTacToe()));
}

Future<void> _tap(WidgetTester tester, String label) async {
  await tester.tap(find.widgetWithText(ElevatedButton, label));
  await tester.pump();
}

void main() {
  testWidgets('starts with X to move and nine numbered squares', (tester) async {
    await _pump(tester);

    expect(find.text("X's turn"), findsOneWidget);
    for (var i = 1; i <= 9; i++) {
      expect(find.text('$i'), findsOneWidget);
    }
    expect(find.text('New game'), findsOneWidget);
  });

  testWidgets('players alternate and taken squares show their mark', (tester) async {
    await _pump(tester);

    await _tap(tester, '1');
    expect(find.text('X'), findsOneWidget);
    expect(find.text("O's turn"), findsOneWidget);

    await _tap(tester, '2');
    expect(find.text('O'), findsOneWidget);
    expect(find.text("X's turn"), findsOneWidget);

    // Tapping a taken square does nothing.
    await _tap(tester, 'X');
    expect(find.text("X's turn"), findsOneWidget);
  });

  testWidgets('three in a row wins and stops further moves', (tester) async {
    await _pump(tester);

    // X: 1, 2, 3 (top row). O: 4, 5.
    await _tap(tester, '1');
    await _tap(tester, '4');
    await _tap(tester, '2');
    await _tap(tester, '5');
    await _tap(tester, '3');

    expect(find.text('X wins!'), findsOneWidget);

    // The game is over, so the remaining square keeps its number.
    await _tap(tester, '6');
    expect(find.text('6'), findsOneWidget);
    expect(find.text('X wins!'), findsOneWidget);
  });

  testWidgets('a full board with no winner is a draw', (tester) async {
    await _pump(tester);

    // Final board:
    // X O X
    // X O O
    // O X X
    for (final square in ['1', '2', '3', '5', '4', '6', '8', '7', '9']) {
      await _tap(tester, square);
    }

    expect(find.text("It's a draw"), findsOneWidget);
  });

  testWidgets('New game clears the board and gives X the first turn', (tester) async {
    await _pump(tester);

    await _tap(tester, '1');
    await _tap(tester, '2');
    await tester.tap(find.text('New game'));
    await tester.pump();

    expect(find.text('X'), findsNothing);
    expect(find.text('O'), findsNothing);
    expect(find.text("X's turn"), findsOneWidget);
    expect(find.text('1'), findsOneWidget);
  });
}
