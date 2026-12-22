import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:expensesdb/expense.dart';
import 'package:expensesdb/expense_store.dart';
import 'package:expensesdb/screens/expenses.dart';

/// In-memory store so the screen can be tested without a device database.
class FakeExpenseStore implements ExpenseStore {
  final List<Expense> items = [];
  int _nextId = 1;

  @override
  Future<List<Expense>> loadAll() async => List.of(items);

  @override
  Future<Expense> add(Expense expense) async {
    final saved = Expense(
      id: _nextId++,
      category: expense.category,
      amountCents: expense.amountCents,
    );
    items.add(saved);
    return saved;
  }

  @override
  Future<void> deleteAll() async => items.clear();
}

Future<void> pumpExpenses(WidgetTester tester, FakeExpenseStore store) async {
  await tester.pumpWidget(
    MaterialApp(home: Expenses(store: store)),
  );
  await tester.pumpAndSettle();
}

Future<void> addAmount(WidgetTester tester, String amount) async {
  await tester.enterText(find.byType(TextField), amount);
  await tester.tap(find.text('Add'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('starts with a total of 0.00 and no rows', (tester) async {
    await pumpExpenses(tester, FakeExpenseStore());

    expect(find.text('Total: 0.00'), findsOneWidget);
    expect(find.byType(ListTile), findsNothing);
    expect(find.text('Amount'), findsOneWidget);
    expect(find.text('Category'), findsOneWidget);
    expect(find.text('Clear all'), findsOneWidget);
  });

  testWidgets('adds expenses as rows and updates the total', (tester) async {
    final store = FakeExpenseStore();
    await pumpExpenses(tester, store);

    await addAmount(tester, '12.50');
    await addAmount(tester, '20');

    expect(find.text('Food 12.50'), findsOneWidget);
    expect(find.text('Food 20.00'), findsOneWidget);
    expect(find.text('Total: 32.50'), findsOneWidget);
    expect(store.items.length, 2);
  });

  testWidgets('uses the selected category', (tester) async {
    await pumpExpenses(tester, FakeExpenseStore());

    await tester.tap(find.byType(DropdownButton<String>));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Transport').last);
    await tester.pumpAndSettle();

    await addAmount(tester, '3.5');

    expect(find.text('Transport 3.50'), findsOneWidget);
  });

  testWidgets('ignores amounts that are not positive numbers', (tester) async {
    final store = FakeExpenseStore();
    await pumpExpenses(tester, store);

    await addAmount(tester, '');
    await addAmount(tester, '0');
    await addAmount(tester, '-5');
    await addAmount(tester, 'abc');

    expect(store.items, isEmpty);
    expect(find.text('Total: 0.00'), findsOneWidget);
  });

  testWidgets('Clear all deletes every expense', (tester) async {
    final store = FakeExpenseStore();
    await pumpExpenses(tester, store);

    await addAmount(tester, '10');
    await addAmount(tester, '5.25');
    await tester.tap(find.text('Clear all'));
    await tester.pumpAndSettle();

    expect(store.items, isEmpty);
    expect(find.byType(ListTile), findsNothing);
    expect(find.text('Total: 0.00'), findsOneWidget);
  });
}
