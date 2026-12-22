import 'package:material_ui/material_ui.dart';
import 'package:pickreturns/screens/choose_country.dart';

class Shipping extends StatefulWidget {
  const Shipping({super.key});

  @override
  State<Shipping> createState() => _ShippingState();
}

class _ShippingState extends State<Shipping> {
  String? _country;

  Future<void> _chooseCountry() async {
    final country = await showModalBottomSheet<String>(
      context: context,
      builder: (context) => const ChooseCountry(),
    );
    if (!mounted || country == null) return;
    setState(() => _country = country);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Shipping')),
      body: Center(
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Text('Country: ${_country ?? 'not chosen'}'),
            ElevatedButton(
              onPressed: _chooseCountry,
              child: const Text('Choose country'),
            ),
          ],
        ),
      ),
    );
  }
}
