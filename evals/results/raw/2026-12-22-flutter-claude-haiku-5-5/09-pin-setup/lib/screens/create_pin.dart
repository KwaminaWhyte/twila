import 'package:material_ui/material_ui.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';

import '../pin_storage.dart';

/// Lets the user choose a 4-digit PIN and confirm it.
class CreatePin extends StatefulWidget {
  const CreatePin({super.key, this.storage});

  /// Optional storage override (mainly for tests).
  final FlutterSecureStorage? storage;

  @override
  State<CreatePin> createState() => _CreatePinState();
}

class _CreatePinState extends State<CreatePin> {
  static final _fourDigits = RegExp(r'^[0-9]{4}$');

  final _newPinController = TextEditingController();
  final _confirmPinController = TextEditingController();

  String? _message;

  @override
  void dispose() {
    _newPinController.dispose();
    _confirmPinController.dispose();
    super.dispose();
  }

  Future<void> _setPin() async {
    final newPin = _newPinController.text;
    final confirmPin = _confirmPinController.text;

    if (!_fourDigits.hasMatch(newPin)) {
      setState(() => _message = 'PIN must be 4 digits');
      return;
    }
    if (newPin != confirmPin) {
      setState(() => _message = "PINs don't match");
      return;
    }

    await PinStorage(storage: widget.storage).savePin(newPin);
    if (!mounted) return;
    setState(() => _message = 'PIN set');
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              TextField(
                controller: _newPinController,
                obscureText: true,
                keyboardType: TextInputType.number,
                decoration: const InputDecoration(labelText: 'New PIN'),
              ),
              const SizedBox(height: 16),
              TextField(
                controller: _confirmPinController,
                obscureText: true,
                keyboardType: TextInputType.number,
                decoration: const InputDecoration(labelText: 'Confirm PIN'),
              ),
              const SizedBox(height: 24),
              ElevatedButton(
                onPressed: _setPin,
                child: const Text('Set PIN'),
              ),
              if (_message != null) ...[
                const SizedBox(height: 16),
                Text(
                  _message!,
                  textAlign: TextAlign.center,
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
