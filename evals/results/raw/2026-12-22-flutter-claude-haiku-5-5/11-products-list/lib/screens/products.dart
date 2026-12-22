import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../api.dart';

/// Lists products loaded from the products API.
///
/// Shows a spinner while loading, the product rows once loaded, a
/// "No products yet" message for an empty list, and an error message with a
/// "Try again" button when loading fails.
class Products extends StatefulWidget {
  const Products({super.key, this.client});

  /// Optional HTTP client, used by tests to replace the network.
  final http.Client? client;

  @override
  State<Products> createState() => _ProductsState();
}

class _ProductsState extends State<Products> {
  late Future<List<Product>> _products;

  @override
  void initState() {
    super.initState();
    _products = _load();
  }

  Future<List<Product>> _load() {
    return fetchProducts(client: widget.client);
  }

  void _retry() {
    setState(() {
      _products = _load();
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Products')),
      body: FutureBuilder<List<Product>>(
        future: _products,
        builder: (context, snapshot) {
          if (snapshot.connectionState != ConnectionState.done) {
            return const Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  CircularProgressIndicator(),
                  SizedBox(height: 16),
                  Text('Loading products…'),
                ],
              ),
            );
          }

          if (snapshot.hasError) {
            return Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const Text("Couldn't load products"),
                  const SizedBox(height: 16),
                  ElevatedButton(
                    onPressed: _retry,
                    child: const Text('Try again'),
                  ),
                ],
              ),
            );
          }

          final products = snapshot.data ?? const <Product>[];
          if (products.isEmpty) {
            return const Center(child: Text('No products yet'));
          }

          return ListView.builder(
            itemCount: products.length,
            itemBuilder: (context, index) {
              final product = products[index];
              return ListTile(
                title: Text(product.name),
                trailing: Text(product.price.toStringAsFixed(2)),
              );
            },
          );
        },
      ),
    );
  }
}
