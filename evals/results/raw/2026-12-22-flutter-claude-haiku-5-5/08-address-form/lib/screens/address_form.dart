import 'package:material_ui/material_ui.dart';

/// A form for entering a delivery address.
///
/// Validates the full name and phone number on save. When both are valid, the
/// messages are replaced by a summary line describing where to deliver.
class AddressForm extends StatefulWidget {
  const AddressForm({super.key});

  @override
  State<AddressForm> createState() => _AddressFormState();
}

class _AddressFormState extends State<AddressForm> {
  static const List<String> _cities = [
    'Accra',
    'Kumasi',
    'Tamale',
    'Cape Coast',
  ];

  final _formKey = GlobalKey<FormState>();
  final _nameController = TextEditingController();
  final _phoneController = TextEditingController();

  String _city = _cities.first;
  String? _summary;

  @override
  void dispose() {
    _nameController.dispose();
    _phoneController.dispose();
    super.dispose();
  }

  String? _validateName(String? value) {
    if (value == null || value.trim().isEmpty) {
      return 'Enter your full name';
    }
    return null;
  }

  String? _validatePhone(String? value) {
    final phone = value?.trim() ?? '';
    if (!RegExp(r'^\d{10}$').hasMatch(phone)) {
      return 'Enter a 10-digit phone number';
    }
    return null;
  }

  void _save() {
    final isValid = _formKey.currentState?.validate() ?? false;
    setState(() {
      _summary = isValid
          ? 'Deliver to ${_nameController.text.trim()}, $_city, '
                '${_phoneController.text.trim()}'
          : null;
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(16),
          child: Form(
            key: _formKey,
            autovalidateMode: AutovalidateMode.onUserInteraction,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                TextFormField(
                  controller: _nameController,
                  decoration: const InputDecoration(
                    labelText: 'Full name',
                    border: OutlineInputBorder(),
                  ),
                  validator: _validateName,
                ),
                const SizedBox(height: 16),
                TextFormField(
                  controller: _phoneController,
                  keyboardType: TextInputType.phone,
                  decoration: const InputDecoration(
                    labelText: 'Phone',
                    border: OutlineInputBorder(),
                  ),
                  validator: _validatePhone,
                ),
                const SizedBox(height: 16),
                DropdownButtonFormField<String>(
                  initialValue: _city,
                  decoration: const InputDecoration(
                    labelText: 'City',
                    border: OutlineInputBorder(),
                  ),
                  items: [
                    for (final city in _cities)
                      DropdownMenuItem<String>(
                        value: city,
                        child: Text(city),
                      ),
                  ],
                  onChanged: (value) {
                    if (value != null) {
                      setState(() => _city = value);
                    }
                  },
                ),
                const SizedBox(height: 24),
                ElevatedButton(
                  onPressed: _save,
                  child: const Text('Save address'),
                ),
                if (_summary != null) ...[
                  const SizedBox(height: 16),
                  Text(_summary!, textAlign: TextAlign.center),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
