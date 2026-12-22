import 'package:material_ui/material_ui.dart';

const int _minQuantity = 1;
const int _maxQuantity = 10;
const double _unitPrice = 120.00;

/// Product page for a single item: shows its price, a quantity stepper,
/// the running total, and an "Add to cart" button.
class ProductDetail extends StatefulWidget {
  const ProductDetail({super.key});

  @override
  State<ProductDetail> createState() => _ProductDetailState();
}

class _ProductDetailState extends State<ProductDetail> {
  int _quantity = _minQuantity;

  // Quantity at the moment "Add to cart" was last tapped, or null if not tapped.
  int? _addedQuantity;

  void _decrement() {
    if (_quantity > _minQuantity) {
      setState(() => _quantity--);
    }
  }

  void _increment() {
    if (_quantity < _maxQuantity) {
      setState(() => _quantity++);
    }
  }

  void _addToCart() {
    setState(() => _addedQuantity = _quantity);
  }

  @override
  Widget build(BuildContext context) {
    final total = _unitPrice * _quantity;

    return Scaffold(
      appBar: AppBar(title: const Text('Kente scarf')),
      body: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Price: ${_unitPrice.toStringAsFixed(2)}'),
            const SizedBox(height: 24),
            Row(
              children: [
                IconButton(
                  tooltip: 'Decrease quantity',
                  onPressed: _quantity > _minQuantity ? _decrement : null,
                  icon: const Icon(Icons.remove),
                ),
                Text('Quantity: $_quantity'),
                IconButton(
                  tooltip: 'Increase quantity',
                  onPressed: _quantity < _maxQuantity ? _increment : null,
                  icon: const Icon(Icons.add),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Text('Total: ${total.toStringAsFixed(2)}'),
            const SizedBox(height: 24),
            FilledButton(
              onPressed: _addToCart,
              child: const Text('Add to cart'),
            ),
            if (_addedQuantity != null) ...[
              const SizedBox(height: 16),
              Text('Added $_addedQuantity to cart'),
            ],
          ],
        ),
      ),
    );
  }
}
