/// The categories an expense can belong to, in picker order.
const List<String> expenseCategories = ['Food', 'Transport', 'Bills'];

/// One expense. Amounts are stored in whole cents to avoid floating point
/// rounding errors.
class Expense {
  const Expense({
    this.id,
    required this.category,
    required this.amountCents,
  });

  /// Database row id. Null until the expense has been saved.
  final int? id;
  final String category;
  final int amountCents;

  String get formattedAmount => formatCents(amountCents);
}

/// Formats cents as a two-decimal string, e.g. 3250 -> "32.50".
String formatCents(int cents) {
  final whole = cents ~/ 100;
  final fraction = (cents % 100).toString().padLeft(2, '0');
  return '$whole.$fraction';
}

/// Parses user input into a positive amount in cents.
///
/// Returns null when the input is not a positive number, so the caller can
/// ignore it.
int? parseAmountToCents(String input) {
  final value = double.tryParse(input.trim());
  if (value == null || !value.isFinite || value <= 0) {
    return null;
  }
  // Guard against values too large to convert to an int safely.
  if (value > 1e12) {
    return null;
  }
  final cents = (value * 100).round();
  return cents > 0 ? cents : null;
}
