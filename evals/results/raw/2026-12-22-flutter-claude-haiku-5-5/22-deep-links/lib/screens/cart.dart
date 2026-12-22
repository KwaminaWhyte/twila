import 'package:material_ui/material_ui.dart';

/// Shows the shopping cart, opened by the `shop://cart` link.
class Cart extends StatelessWidget {
  const Cart({super.key});

  @override
  Widget build(BuildContext context) {
    return const Scaffold(
      body: Center(child: Text('Your cart is empty')),
    );
  }
}
