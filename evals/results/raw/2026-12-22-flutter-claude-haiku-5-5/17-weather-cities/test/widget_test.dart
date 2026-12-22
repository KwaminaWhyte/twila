import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:weathercities/screens/weather.dart';

// Canned API answers: Accra and Kumasi succeed, Tamale fails on purpose.
http.Client _cannedClient() {
  return MockClient((request) async {
    final city = request.url.queryParameters['city'];
    if (city == 'Accra') {
      return http.Response(
        jsonEncode({'city': 'Accra', 'temp': 31, 'summary': 'Sunny'}),
        200,
      );
    }
    if (city == 'Kumasi') {
      return http.Response(
        jsonEncode({'city': 'Kumasi', 'temp': 28, 'summary': 'Cloudy'}),
        200,
      );
    }
    return http.Response('Server error', 500);
  });
}

Future<void> _pumpWeather(WidgetTester tester) async {
  await tester.pumpWidget(
    MaterialApp(home: Weather(client: _cannedClient())),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('starts on Accra and shows its weather', (tester) async {
    await _pumpWeather(tester);

    expect(find.text('Weather in Accra'), findsOneWidget);
    expect(find.text('31°'), findsOneWidget);
    expect(find.text('Sunny'), findsOneWidget);
    expect(find.text('Accra'), findsOneWidget);
    expect(find.text('Kumasi'), findsOneWidget);
    expect(find.text('Tamale'), findsOneWidget);
  });

  testWidgets('picking Kumasi loads Kumasi', (tester) async {
    await _pumpWeather(tester);

    await tester.tap(find.text('Kumasi'));
    await tester.pumpAndSettle();

    expect(find.text('Weather in Kumasi'), findsOneWidget);
    expect(find.text('28°'), findsOneWidget);
    expect(find.text('Cloudy'), findsOneWidget);
    expect(find.text('Weather in Accra'), findsNothing);
  });

  testWidgets('a failed request shows an error naming the city', (
    tester,
  ) async {
    await _pumpWeather(tester);

    await tester.tap(find.text('Tamale'));
    await tester.pumpAndSettle();

    expect(find.text("Couldn't get the weather for Tamale"), findsOneWidget);
    expect(find.text('Weather in Tamale'), findsNothing);
  });
}
