import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:pulltorefresh/screens/rates.dart';

void main() {
  testWidgets('shows updated time and one row per currency', (tester) async {
    final client = MockClient((request) async {
      return http.Response(
        jsonEncode({
          'updated': '09:00',
          'rates': [
            {'code': 'USD', 'rate': 11.4},
          ],
        }),
        200,
      );
    });

    await tester.pumpWidget(MaterialApp(home: Rates(client: client)));
    await tester.pumpAndSettle();

    expect(find.text('Updated 09:00'), findsOneWidget);
    expect(find.text('USD 11.40'), findsOneWidget);
  });

  testWidgets('pulling the list down fetches the rates again', (tester) async {
    var calls = 0;
    final client = MockClient((request) async {
      calls++;
      return http.Response(
        jsonEncode({
          'updated': calls == 1 ? '09:00' : '10:00',
          'rates': [
            {'code': 'USD', 'rate': 11.4},
          ],
        }),
        200,
      );
    });

    await tester.pumpWidget(MaterialApp(home: Rates(client: client)));
    await tester.pumpAndSettle();
    expect(calls, 1);
    expect(find.text('Updated 09:00'), findsOneWidget);

    await tester.fling(find.byType(ListView), const Offset(0, 300), 1000);
    await tester.pumpAndSettle();

    expect(calls, 2);
    expect(find.text('Updated 10:00'), findsOneWidget);
  });
}
