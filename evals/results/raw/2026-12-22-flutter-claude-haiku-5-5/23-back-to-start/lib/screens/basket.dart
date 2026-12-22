import 'package:material_ui/material_ui.dart';

import 'payment.dart';

class Basket extends StatelessWidget {
  const Basket({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Your basket')),
      body: Center(
        child: ElevatedButton(
          onPressed: () {
            Navigator.of(context).push(
              MaterialPageRoute(builder: (_) => const Payment()),
            );
          },
          child: const Text('Checkout'),
        ),
      ),
    );
  }
}
