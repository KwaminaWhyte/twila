import 'package:material_ui/material_ui.dart';

import 'screens/basket.dart';

void main() {
  runApp(const MyApp());
}

class MyApp extends StatelessWidget {
  const MyApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Checkout',
      theme: ThemeData(
        colorScheme: .fromSeed(seedColor: Colors.deepPurple),
      ),
      // Basket is the root route, so the checkout flow can pop back to it.
      home: const Basket(),
    );
  }
}
