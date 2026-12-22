import 'dart:convert';

import 'package:http/http.dart' as http;

const String _apiHost = 'api.example.com';

/// The weather for one city, as returned by `GET /weather?city=...`.
class WeatherReport {
  const WeatherReport({
    required this.city,
    required this.temp,
    required this.summary,
  });

  factory WeatherReport.fromJson(Map<String, dynamic> json) {
    return WeatherReport(
      city: json['city'] as String,
      temp: (json['temp'] as num).round(),
      summary: json['summary'] as String,
    );
  }

  final String city;
  final int temp;
  final String summary;
}

/// Thrown when the weather API answers with something other than a success.
class WeatherException implements Exception {
  const WeatherException(this.message);

  final String message;

  @override
  String toString() => 'WeatherException: $message';
}

/// Loads the weather for [city].
///
/// Pass [client] to control the HTTP transport (for example in tests); when it
/// is omitted a new client is created and closed after the request.
Future<WeatherReport> fetchWeather(String city, {http.Client? client}) async {
  final httpClient = client ?? http.Client();
  try {
    final response = await httpClient.get(
      Uri.https(_apiHost, '/weather', {'city': city}),
    );
    if (response.statusCode != 200) {
      throw WeatherException(
        'HTTP ${response.statusCode} while loading $city',
      );
    }
    final json = jsonDecode(response.body);
    if (json is! Map<String, dynamic>) {
      throw WeatherException('Unexpected response while loading $city');
    }
    return WeatherReport.fromJson(json);
  } finally {
    if (client == null) {
      httpClient.close();
    }
  }
}
