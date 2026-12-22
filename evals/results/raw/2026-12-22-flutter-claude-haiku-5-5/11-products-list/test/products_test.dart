import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:productslist/screens/products.dart';

Widget _wrap(http.Client client) {
  return MaterialApp(home: Products(client: client));
}

http.Client _clientReturning(int status, Object body) {
  return MockClient((request) async {
    expect(request.method, 'GET');
    expect(request.url.toString(), 'https://api.example.com/products');
    return http.Response(jsonEncode(body), status,
        headers: {'content-type': 'application/json'});
  });
}

void main() {
  testWidgets('shows a spinner and loading text while loading', (tester) async {
    final completer = Completer<http.Response>();
    final client = MockClient((_) => completer.future);

    await tester.pumpWidget(_wrap(client));

    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(find.text('Loading products…'), findsOneWidget);

    completer.complete(http.Response('[]', 200));
    await tester.pumpAndSettle();
    expect(find.text('Loading products…'), findsNothing);
  });

  testWidgets('shows one row per product with price to two decimals',
      (tester) async {
    await tester.pumpWidget(_wrap(_clientReturning(200, [
      {'id': 1, 'name': 'Shea butter', 'price': 45.0},
      {'id': 2, 'name': 'Black soap', 'price': 6},
    ])));
    await tester.pumpAndSettle();

    expect(find.byType(ListTile), findsNWidgets(2));
    expect(find.text('Shea butter'), findsOneWidget);
    expect(find.text('45.00'), findsOneWidget);
    expect(find.text('Black soap'), findsOneWidget);
    expect(find.text('6.00'), findsOneWidget);
  });

  testWidgets('shows "No products yet" for an empty array', (tester) async {
    await tester.pumpWidget(_wrap(_clientReturning(200, [])));
    await tester.pumpAndSettle();

    expect(find.text('No products yet'), findsOneWidget);
    expect(find.byType(ListTile), findsNothing);
  });

  testWidgets('shows error and retries when Try again is tapped',
      (tester) async {
    var calls = 0;
    final client = MockClient((_) async {
      calls++;
      if (calls == 1) return http.Response('boom', 500);
      return http.Response(
          jsonEncode([
            {'id': 1, 'name': 'Shea butter', 'price': 45.0}
          ]),
          200);
    });

    await tester.pumpWidget(_wrap(client));
    await tester.pumpAndSettle();

    expect(find.text("Couldn't load products"), findsOneWidget);
    expect(find.text('Try again'), findsOneWidget);

    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();

    expect(calls, 2);
    expect(find.text("Couldn't load products"), findsNothing);
    expect(find.text('Shea butter'), findsOneWidget);
  });

  testWidgets('shows error when offline', (tester) async {
    final client = MockClient((_) async {
      throw http.ClientException('Network is unreachable');
    });

    await tester.pumpWidget(_wrap(client));
    await tester.pumpAndSettle();

    expect(find.text("Couldn't load products"), findsOneWidget);
    expect(find.text('Try again'), findsOneWidget);
  });
}
