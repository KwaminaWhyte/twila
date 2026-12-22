import 'package:material_ui/material_ui.dart';

class Done extends StatelessWidget {
  const Done({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Text('Order placed'),
            const SizedBox(height: 16),
            ElevatedButton(
              // The flow starts at the root route (Basket), so popping until
              // the first route closes Done and Payment and lands on Basket.
              onPressed: () {
                Navigator.of(context).popUntil((route) => route.isFirst);
              },
              child: const Text('Back to shop'),
            ),
          ],
        ),
      ),
    );
  }
}
