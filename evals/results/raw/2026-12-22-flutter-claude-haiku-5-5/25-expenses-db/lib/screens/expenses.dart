import 'package:material_ui/material_ui.dart';

import '../expense.dart';
import '../expense_store.dart';

class Expenses extends StatefulWidget {
  const Expenses({super.key, this.store});

  /// Where expenses are saved. Defaults to the phone's local database.
  final ExpenseStore? store;

  @override
  State<Expenses> createState() => _ExpensesState();
}

class _ExpensesState extends State<Expenses> {
  late final ExpenseStore _store;
  final TextEditingController _amountController = TextEditingController();

  List<Expense> _expenses = [];
  String _category = expenseCategories.first;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _store = widget.store ?? SqfliteExpenseStore();
    _load();
  }

  @override
  void dispose() {
    _amountController.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final expenses = await _store.loadAll();
    if (!mounted) return;
    setState(() {
      _expenses = expenses;
      _loading = false;
    });
  }

  Future<void> _add() async {
    final cents = parseAmountToCents(_amountController.text);
    if (cents == null) {
      // Not a positive number: ignore it.
      return;
    }
    final saved = await _store.add(
      Expense(category: _category, amountCents: cents),
    );
    if (!mounted) return;
    setState(() {
      _expenses = [..._expenses, saved];
      _amountController.clear();
    });
  }

  Future<void> _clearAll() async {
    await _store.deleteAll();
    if (!mounted) return;
    setState(() {
      _expenses = [];
    });
  }

  @override
  Widget build(BuildContext context) {
    final totalCents = _expenses.fold<int>(
      0,
      (sum, expense) => sum + expense.amountCents,
    );

    return Scaffold(
      appBar: AppBar(title: const Text('Expenses')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              'Total: ${formatCents(totalCents)}',
              style: Theme.of(context).textTheme.headlineSmall,
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 16),
            TextField(
              controller: _amountController,
              keyboardType: const TextInputType.numberWithOptions(decimal: true),
              decoration: const InputDecoration(labelText: 'Amount'),
            ),
            const SizedBox(height: 12),
            InputDecorator(
              decoration: const InputDecoration(labelText: 'Category'),
              child: DropdownButtonHideUnderline(
                child: DropdownButton<String>(
                  value: _category,
                  isExpanded: true,
                  items: [
                    for (final category in expenseCategories)
                      DropdownMenuItem(value: category, child: Text(category)),
                  ],
                  onChanged: (value) {
                    if (value != null) {
                      setState(() => _category = value);
                    }
                  },
                ),
              ),
            ),
            const SizedBox(height: 12),
            FilledButton(onPressed: _add, child: const Text('Add')),
            const Divider(height: 32),
            Expanded(
              child: _loading
                  ? const Center(child: CircularProgressIndicator())
                  : ListView.builder(
                      itemCount: _expenses.length,
                      itemBuilder: (context, index) {
                        final expense = _expenses[index];
                        return ListTile(
                          title: Text(
                            '${expense.category} ${expense.formattedAmount}',
                          ),
                        );
                      },
                    ),
            ),
            TextButton(onPressed: _clearAll, child: const Text('Clear all')),
          ],
        ),
      ),
    );
  }
}
