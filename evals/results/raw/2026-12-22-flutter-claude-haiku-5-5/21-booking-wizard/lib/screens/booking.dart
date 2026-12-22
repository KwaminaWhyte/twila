import 'package:material_ui/material_ui.dart';

/// A three-step booking flow: name, day, then a summary to confirm.
class Booking extends StatefulWidget {
  const Booking({super.key});

  @override
  State<Booking> createState() => _BookingState();
}

class _BookingState extends State<Booking> {
  static const List<String> _days = ['Mon', 'Tue', 'Wed'];

  int _step = 1;
  final TextEditingController _nameController = TextEditingController();
  String? _day;
  bool _booked = false;

  @override
  void dispose() {
    _nameController.dispose();
    super.dispose();
  }

  String get _name => _nameController.text.trim();

  bool get _canGoNext {
    switch (_step) {
      case 1:
        return _name.isNotEmpty;
      case 2:
        return _day != null;
      default:
        return false;
    }
  }

  void _next() {
    if (_canGoNext && _step < 3) {
      setState(() => _step++);
    }
  }

  void _back() {
    if (_step > 1) {
      setState(() => _step--);
    }
  }

  void _pickDay(String day) {
    setState(() => _day = day);
  }

  void _confirm() {
    setState(() => _booked = true);
  }

  Widget _stepContent() {
    switch (_step) {
      case 1:
        return TextField(
          controller: _nameController,
          decoration: const InputDecoration(labelText: 'Your name'),
          onChanged: (_) => setState(() {}),
        );
      case 2:
        return Row(
          spacing: 12,
          children: [for (final day in _days) Expanded(child: _dayButton(day))],
        );
      default:
        return Text(
          '$_name on $_day',
          style: Theme.of(context).textTheme.headlineSmall,
        );
    }
  }

  Widget _dayButton(String day) {
    if (_day == day) {
      return FilledButton(
        onPressed: () => _pickDay(day),
        child: Text(day),
      );
    }
    return OutlinedButton(
      onPressed: () => _pickDay(day),
      child: Text(day),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Booking')),
      body: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              'Step $_step of 3',
              style: Theme.of(context).textTheme.titleMedium,
            ),
            const SizedBox(height: 24),
            _stepContent(),
            const Spacer(),
            Row(
              spacing: 12,
              children: [
                if (_step > 1)
                  Expanded(
                    child: OutlinedButton(
                      onPressed: _back,
                      child: const Text('Back'),
                    ),
                  ),
                Expanded(
                  child: _step < 3
                      ? FilledButton(
                          onPressed: _canGoNext ? _next : null,
                          child: const Text('Next'),
                        )
                      : FilledButton(
                          onPressed: _booked ? null : _confirm,
                          child: Text(_booked ? 'Booked!' : 'Confirm'),
                        ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
