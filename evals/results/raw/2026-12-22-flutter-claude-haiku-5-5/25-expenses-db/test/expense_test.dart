import 'package:flutter_test/flutter_test.dart';

import 'package:expensesdb/expense.dart';

void main() {
  group('parseAmountToCents', () {
    test('accepts positive numbers and converts them to cents', () {
      expect(parseAmountToCents('12.50'), 1250);
      expect(parseAmountToCents('20'), 2000);
      expect(parseAmountToCents(' 3.5 '), 350);
      expect(parseAmountToCents('0.01'), 1);
    });

    test('rejects values that are not positive numbers', () {
      expect(parseAmountToCents(''), isNull);
      expect(parseAmountToCents('0'), isNull);
      expect(parseAmountToCents('0.00'), isNull);
      expect(parseAmountToCents('-4'), isNull);
      expect(parseAmountToCents('abc'), isNull);
      expect(parseAmountToCents('NaN'), isNull);
      expect(parseAmountToCents('Infinity'), isNull);
    });
  });

  group('formatCents', () {
    test('always shows two decimal places', () {
      expect(formatCents(3250), '32.50');
      expect(formatCents(1205), '12.05');
      expect(formatCents(7), '0.07');
      expect(formatCents(0), '0.00');
    });
  });
}
