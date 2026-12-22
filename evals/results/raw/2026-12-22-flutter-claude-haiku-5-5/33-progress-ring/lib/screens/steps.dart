import 'package:material_ui/material_ui.dart';

import '../widgets/progress_ring.dart';

const int _goal = 10000;
const int _increment = 1000;
const int _startingSteps = 3000;

/// Shows today's step count as a ring filling toward a 10,000 step goal.
class Steps extends StatefulWidget {
  const Steps({super.key});

  @override
  State<Steps> createState() => _StepsState();
}

class _StepsState extends State<Steps> {
  int _steps = _startingSteps;

  bool get _goalReached => _steps >= _goal;

  void _addSteps() {
    setState(() {
      _steps = (_steps + _increment).clamp(0, _goal);
    });
  }

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;

    return Scaffold(
      appBar: AppBar(title: const Text('Steps')),
      body: Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              ProgressRing(
                progress: _steps / _goal,
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 32),
                  child: Text(
                    '${_formatNumber(_steps)} of ${_formatNumber(_goal)} steps',
                    textAlign: TextAlign.center,
                    style: textTheme.titleLarge,
                  ),
                ),
              ),
              const SizedBox(height: 24),
              SizedBox(
                height: 32,
                child: Center(
                  child: _goalReached
                      ? Text(
                          'Goal reached!',
                          style: textTheme.titleMedium?.copyWith(
                            color: Theme.of(context).colorScheme.primary,
                          ),
                        )
                      : null,
                ),
              ),
              const SizedBox(height: 16),
              FilledButton(
                onPressed: _goalReached ? null : _addSteps,
                child: const Text('Add 1,000 steps'),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Formats a non-negative integer with comma thousands separators, e.g. 10000 -> "10,000".
String _formatNumber(int value) {
  final digits = value.toString();
  final buffer = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) {
      buffer.write(',');
    }
    buffer.write(digits[i]);
  }
  return buffer.toString();
}
