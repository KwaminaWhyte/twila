import 'dart:convert';

import 'package:http/http.dart' as http;

/// A product returned by the products endpoint.
class Product {
  const Product({required this.id, required this.name, required this.price});

  final int id;
  final String name;
  final double price;

  factory Product.fromJson(Map<String, dynamic> json) {
    return Product(
      id: json['id'] as int,
      name: json['name'] as String,
      price: (json['price'] as num).toDouble(),
    );
  }
}

/// Thrown when the products could not be loaded (server error, offline,
/// timeout, or an unexpected response body).
class ProductsException implements Exception {
  const ProductsException(this.message);

  final String message;

  @override
  String toString() => 'ProductsException: $message';
}

final Uri productsUri = Uri.parse('https://api.example.com/products');

/// Fetches the product list from `GET https://api.example.com/products`.
///
/// Pass [client] to override the HTTP client (useful in tests).
Future<List<Product>> fetchProducts({http.Client? client}) async {
  final httpClient = client ?? http.Client();
  try {
    final response = await httpClient
        .get(productsUri, headers: {'Accept': 'application/json'})
        .timeout(const Duration(seconds: 15));

    if (response.statusCode != 200) {
      throw ProductsException('HTTP ${response.statusCode}');
    }

    final decoded = jsonDecode(response.body);
    if (decoded is! List) {
      throw const ProductsException('Expected a JSON array');
    }

    return decoded
        .map((item) => Product.fromJson(item as Map<String, dynamic>))
        .toList();
  } on ProductsException {
    rethrow;
  } catch (e) {
    throw ProductsException(e.toString());
  } finally {
    if (client == null) httpClient.close();
  }
}
