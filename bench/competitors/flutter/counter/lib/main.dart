// The same screen as examples/counter.twl: a title and a button.
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// Tells the benchmark when the first frame with content is drawn
/// (Android `Fully drawn`, iOS "Bench: content in N ms").
void contentDrawn() {
  WidgetsBinding.instance.addPostFrameCallback((_) {
    const MethodChannel('bench').invokeMethod('contentDrawn');
  });
}

void main() {
  runApp(const CounterApp());
  contentDrawn();
}

class CounterApp extends StatelessWidget {
  const CounterApp({super.key});

  @override
  Widget build(BuildContext context) =>
      const MaterialApp(title: 'Counter', home: CounterScreen());
}

class CounterScreen extends StatefulWidget {
  const CounterScreen({super.key});

  @override
  State<CounterScreen> createState() => _CounterScreenState();
}

class _CounterScreenState extends State<CounterScreen> {
  int count = 0;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          spacing: 16,
          children: [
            Text(
              'Tapped $count times',
              style: Theme.of(context).textTheme.headlineMedium,
            ),
            FilledButton(
              onPressed: () => setState(() => count += 1),
              child: const Text('Tap me'),
            ),
            if (count > 0)
              TextButton(
                onPressed: () => setState(() => count = 0),
                child: const Text('Reset'),
              ),
          ],
        ),
      ),
    );
  }
}
