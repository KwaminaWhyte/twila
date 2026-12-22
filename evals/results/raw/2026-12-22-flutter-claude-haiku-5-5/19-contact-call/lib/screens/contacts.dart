import 'package:material_ui/material_ui.dart';

import '../models/contact.dart';
import 'contact_detail.dart';

class Contacts extends StatelessWidget {
  const Contacts({super.key});

  @override
  Widget build(BuildContext context) {
    final sorted = [...contacts]
      ..sort((a, b) => a.name.toLowerCase().compareTo(b.name.toLowerCase()));

    return Scaffold(
      appBar: AppBar(title: const Text('Contacts')),
      body: ListView.builder(
        itemCount: sorted.length,
        itemBuilder: (context, index) {
          final contact = sorted[index];
          return ListTile(
            title: Text(contact.name),
            subtitle: Text(contact.number),
            onTap: () {
              Navigator.of(context).push(
                MaterialPageRoute(
                  builder: (_) => ContactDetail(contact: contact),
                ),
              );
            },
          );
        },
      ),
    );
  }
}
