import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../models/contact.dart';

class ContactDetail extends StatelessWidget {
  const ContactDetail({super.key, required this.contact});

  final Contact contact;

  Future<void> _open(BuildContext context, Uri uri) async {
    final messenger = ScaffoldMessenger.of(context);
    final opened = await launchUrl(uri);
    if (!opened) {
      messenger.showSnackBar(
        const SnackBar(content: Text('Could not open the app.')),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(contact.name)),
      body: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              contact.name,
              style: Theme.of(context).textTheme.headlineMedium,
            ),
            const SizedBox(height: 8),
            Text(
              contact.number,
              style: Theme.of(context).textTheme.titleMedium,
            ),
            const SizedBox(height: 32),
            ElevatedButton.icon(
              icon: const Icon(Icons.call),
              label: const Text('Call'),
              onPressed: () =>
                  _open(context, Uri(scheme: 'tel', path: contact.number)),
            ),
            const SizedBox(height: 12),
            OutlinedButton.icon(
              icon: const Icon(Icons.message),
              label: const Text('Send a text'),
              onPressed: () =>
                  _open(context, Uri(scheme: 'sms', path: contact.number)),
            ),
          ],
        ),
      ),
    );
  }
}
