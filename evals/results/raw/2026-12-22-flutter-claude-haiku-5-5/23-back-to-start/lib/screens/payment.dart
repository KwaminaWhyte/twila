import 'package:material_ui/material_ui.dart';

import 'done.dart';

class Payment extends StatelessWidget {
  const Payment({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Pay GHS 50')),
      body: Center(
        child: ElevatedButton(
          onPressed: () {
            // Replace Payment so it is not left in the back stack.
            Navigator.of(context).pushReplacement(
              MaterialPageRoute(builder: (_) => const Done()),
            );
          },
          child: const Text('Pay now'),
        ),
      ),
    );
  }
}
