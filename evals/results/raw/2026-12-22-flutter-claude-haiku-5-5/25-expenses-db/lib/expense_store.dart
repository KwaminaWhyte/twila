import 'package:sqflite/sqflite.dart';

import 'expense.dart';

/// Persistence for expenses. The screen depends on this interface so tests
/// can use an in-memory implementation.
abstract class ExpenseStore {
  Future<List<Expense>> loadAll();

  /// Saves [expense] and returns it with its new id.
  Future<Expense> add(Expense expense);

  Future<void> deleteAll();
}

/// SQLite-backed store on the device. Each expense is one row in the
/// `expenses` table.
class SqfliteExpenseStore implements ExpenseStore {
  SqfliteExpenseStore();

  static const _fileName = 'expenses.db';
  static const _table = 'expenses';

  Future<Database>? _database;

  Future<Database> _open() {
    return _database ??= () async {
      final dir = await getDatabasesPath();
      return openDatabase(
        '$dir/$_fileName',
        version: 1,
        onCreate: (db, version) async {
          await db.execute('''
            CREATE TABLE $_table (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              category TEXT NOT NULL,
              amount_cents INTEGER NOT NULL
            )
          ''');
        },
      );
    }();
  }

  @override
  Future<List<Expense>> loadAll() async {
    final db = await _open();
    final rows = await db.query(_table, orderBy: 'id ASC');
    return rows
        .map(
          (row) => Expense(
            id: row['id'] as int,
            category: row['category'] as String,
            amountCents: row['amount_cents'] as int,
          ),
        )
        .toList();
  }

  @override
  Future<Expense> add(Expense expense) async {
    final db = await _open();
    final id = await db.insert(_table, {
      'category': expense.category,
      'amount_cents': expense.amountCents,
    });
    return Expense(
      id: id,
      category: expense.category,
      amountCents: expense.amountCents,
    );
  }

  @override
  Future<void> deleteAll() async {
    final db = await _open();
    await db.delete(_table);
  }
}
