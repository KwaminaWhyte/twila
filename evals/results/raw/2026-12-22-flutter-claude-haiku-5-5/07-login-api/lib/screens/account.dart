import 'package:material_ui/material_ui.dart';

class Account extends StatelessWidget {
  const Account({super.key, required this.name});

  final String name;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Account')),
      body: Center(
        child: Text(
          'Hi, $name',
          style: Theme.of(context).textTheme.headlineMedium,
        ),
      ),
    );
  }
}
