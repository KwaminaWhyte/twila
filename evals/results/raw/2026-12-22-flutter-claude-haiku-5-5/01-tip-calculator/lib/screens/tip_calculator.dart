import 'package:material_ui/material_ui.dart';

class TipCalculator extends StatefulWidget {
  const TipCalculator({super.key});

  @override
  State<TipCalculator> createState() => _TipCalculatorState();
}

class _TipCalculatorState extends State<TipCalculator> {
  static const List<int> _tipPercents = [10, 15, 20];

  final TextEditingController _billController = TextEditingController();
  int _tipPercent = 15;

  @override
  void dispose() {
    _billController.dispose();
    super.dispose();
  }

  double? get _bill => double.tryParse(_billController.text.trim());

  @override
  Widget build(BuildContext context) {
    final bill = _bill;

    return Scaffold(
      appBar: AppBar(title: const Text('Tip Calculator')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            TextField(
              controller: _billController,
              keyboardType: const TextInputType.numberWithOptions(decimal: true),
              decoration: const InputDecoration(hintText: 'Bill amount'),
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 16),
            Row(
              children: [
                for (final percent in _tipPercents) ...[
                  Expanded(
                    child: percent == _tipPercent
                        ? FilledButton(
                            onPressed: () => setState(() => _tipPercent = percent),
                            child: Text('$percent%'),
                          )
                        : OutlinedButton(
                            onPressed: () => setState(() => _tipPercent = percent),
                            child: Text('$percent%'),
                          ),
                  ),
                  if (percent != _tipPercents.last) const SizedBox(width: 8),
                ],
              ],
            ),
            const SizedBox(height: 24),
            if (bill == null)
              const Text('Enter the bill amount', textAlign: TextAlign.center)
            else ...[
              Text('Tip: ${(bill * _tipPercent / 100).toStringAsFixed(2)}',
                  style: Theme.of(context).textTheme.titleLarge),
              const SizedBox(height: 8),
              Text('Total: ${(bill * (100 + _tipPercent) / 100).toStringAsFixed(2)}',
                  style: Theme.of(context).textTheme.titleLarge),
            ],
          ],
        ),
      ),
    );
  }
}
