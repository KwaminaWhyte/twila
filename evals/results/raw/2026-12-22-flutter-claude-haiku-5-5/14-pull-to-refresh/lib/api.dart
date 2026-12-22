import 'dart:convert';

import 'package:http/http.dart' as http;

final Uri ratesUri = Uri.parse('https://api.example.com/rates');

class Rate {
  const Rate({required this.code, required this.rate});

  final String code;
  final double rate;
}

class RatesResponse {
  const RatesResponse({required this.updated, required this.rates});

  final String updated;
  final List<Rate> rates;

  factory RatesResponse.fromJson(Map<String, dynamic> json) {
    final list = (json['rates'] as List<dynamic>? ?? const []);
    return RatesResponse(
      updated: json['updated'] as String,
      rates: list
          .map((e) => e as Map<String, dynamic>)
          .map((e) => Rate(
                code: e['code'] as String,
                rate: (e['rate'] as num).toDouble(),
              ))
          .toList(),
    );
  }
}

/// Fetches the current exchange rates from [ratesUri].
///
/// Throws an [Exception] when the response status is not 200.
Future<RatesResponse> fetchRates({http.Client? client}) async {
  final httpClient = client ?? http.Client();
  try {
    final response = await httpClient.get(ratesUri);
    if (response.statusCode != 200) {
      throw Exception('Request failed with status ${response.statusCode}');
    }
    final json = jsonDecode(response.body) as Map<String, dynamic>;
    return RatesResponse.fromJson(json);
  } finally {
    if (client == null) httpClient.close();
  }
}
