import type { SQLiteDatabase } from 'expo-sqlite';

export const CATEGORIES = ['Food', 'Transport', 'Bills'] as const;
export type Category = (typeof CATEGORIES)[number];

export type Expense = {
  id: number;
  category: Category;
  amountCents: number;
  createdAt: number;
};

type ExpenseRow = {
  id: number;
  category: Category;
  amount_cents: number;
  created_at: number;
};

export async function initExpensesDatabase(db: SQLiteDatabase): Promise<void> {
  await db.execAsync(`
    CREATE TABLE IF NOT EXISTS expenses (
      id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
      category TEXT NOT NULL,
      amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
      created_at INTEGER NOT NULL
    );
  `);
}

/**
 * Parses a user-entered amount such as "12", "12.5" or "12.50" into integer cents.
 * Returns null when the input is not a positive number.
 */
export function parseAmountToCents(input: string): number | null {
  const trimmed = input.trim();
  if (!/^(\d+\.?\d*|\.\d+)$/.test(trimmed)) {
    return null;
  }
  const value = Number(trimmed);
  if (!Number.isFinite(value) || value <= 0) {
    return null;
  }
  const cents = Math.round(value * 100);
  return cents > 0 ? cents : null;
}

export function formatCents(cents: number): string {
  return (cents / 100).toFixed(2);
}

export async function listExpenses(db: SQLiteDatabase): Promise<Expense[]> {
  const rows = await db.getAllAsync<ExpenseRow>(
    'SELECT id, category, amount_cents, created_at FROM expenses ORDER BY id ASC'
  );
  return rows.map((row) => ({
    id: row.id,
    category: row.category,
    amountCents: row.amount_cents,
    createdAt: row.created_at,
  }));
}

export async function addExpense(
  db: SQLiteDatabase,
  category: Category,
  amountCents: number
): Promise<void> {
  await db.runAsync(
    'INSERT INTO expenses (category, amount_cents, created_at) VALUES (?, ?, ?)',
    category,
    amountCents,
    Date.now()
  );
}

export async function clearExpenses(db: SQLiteDatabase): Promise<void> {
  await db.runAsync('DELETE FROM expenses');
}
