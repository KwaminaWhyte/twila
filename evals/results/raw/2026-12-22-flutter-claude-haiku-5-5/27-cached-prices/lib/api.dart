import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:http/http.dart' as http;

const String pricesUrl = 'https://api.example.com/prices';

/// One row of the market price list, e.g. `{"item": "Rice 5kg", "price": 95.0}`.
class PriceItem {
  const PriceItem({required this.item, required this.price});

  final String item;
  final double price;

  factory PriceItem.fromJson(Map<String, dynamic> json) {
    return PriceItem(
      item: json['item'] as String,
      price: (json['price'] as num).toDouble(),
    );
  }

  Map<String, dynamic> toJson() => {'item': item, 'price': price};
}

/// Loads `GET /prices`. Throws when the request fails; network failures surface
/// as the original exception (see [isOfflineError]).
Future<List<PriceItem>> fetchPrices({http.Client? client}) async {
  final httpClient = client ?? http.Client();
  try {
    final response = await httpClient
        .get(Uri.parse(pricesUrl))
        .timeout(const Duration(seconds: 10));
    if (response.statusCode != 200) {
      throw HttpException('Unexpected status ${response.statusCode}',
          uri: Uri.parse(pricesUrl));
    }
    final list = jsonDecode(response.body) as List<dynamic>;
    return list
        .map((e) => PriceItem.fromJson(e as Map<String, dynamic>))
        .toList();
  } finally {
    if (client == null) httpClient.close();
  }
}

/// True when the error means the device could not reach the server at all.
bool isOfflineError(Object error) {
  return error is SocketException ||
      error is http.ClientException ||
      error is TimeoutException;
}
