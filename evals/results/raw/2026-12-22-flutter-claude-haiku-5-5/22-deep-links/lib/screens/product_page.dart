import 'package:material_ui/material_ui.dart';

/// Shows a single product, identified by the id from a `shop://product/<id>` link.
class ProductPage extends StatelessWidget {
  const ProductPage({super.key, required this.id});

  final String id;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Center(child: Text('Product $id')),
    );
  }
}
