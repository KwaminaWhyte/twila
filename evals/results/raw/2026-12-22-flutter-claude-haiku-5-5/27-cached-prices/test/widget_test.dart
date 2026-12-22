import 'dart:io';

import 'package:cachedprices/api.dart';
import 'package:cachedprices/screens/prices.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

const _rice = PriceItem(item: 'Rice 5kg', price: 95.0);
const _oil = PriceItem(item: 'Cooking oil 1L', price: 42.5);
const _offlineText = 'Offline: showing saved prices';

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  testWidgets('shows fetched prices and no offline notice when online',
      (tester) async {
    await tester.pumpWidget(MaterialApp(
      home: Prices(fetch: () async => [_rice, _oil]),
    ));
    await tester.pumpAndSettle();

    expect(find.text('Rice 5kg: 95.00'), findsOneWidget);
    expect(find.text('Cooking oil 1L: 42.50'), findsOneWidget);
    expect(find.text(_offlineText), findsNothing);
  });

  testWidgets('shows saved prices offline and hides notice once back online',
      (tester) async {
    // First launch: online, prices get saved to the device.
    await tester.pumpWidget(MaterialApp(
      home: Prices(fetch: () async => [_rice]),
    ));
    await tester.pumpAndSettle();
    await tester.pumpWidget(const SizedBox());

    // Second launch: no signal. Saved prices appear and the notice shows.
    var online = false;
    Future<List<PriceItem>> fetch() async {
      if (!online) throw const SocketException('no route to host');
      return [_rice, _oil];
    }

    await tester.pumpWidget(MaterialApp(home: Prices(fetch: fetch)));
    await tester.pumpAndSettle();

    expect(find.text('Rice 5kg: 95.00'), findsOneWidget);
    expect(find.text(_offlineText), findsOneWidget);

    // Connection comes back; the next retry succeeds and the notice goes away.
    online = true;
    await tester.pump(const Duration(seconds: 31));
    await tester.pumpAndSettle();

    expect(find.text(_offlineText), findsNothing);
    expect(find.text('Cooking oil 1L: 42.50'), findsOneWidget);
  });

  testWidgets('non-network errors do not show the offline notice',
      (tester) async {
    await tester.pumpWidget(MaterialApp(
      home: Prices(fetch: () async => throw const FormatException('bad')),
    ));
    await tester.pumpAndSettle();

    expect(find.text(_offlineText), findsNothing);
    expect(find.text('No prices yet'), findsOneWidget);
  });
}
