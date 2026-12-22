import 'package:material_ui/material_ui.dart';

class Inbox extends StatefulWidget {
  const Inbox({super.key});

  @override
  State<Inbox> createState() => _InboxState();
}

class _InboxState extends State<Inbox> {
  int _newMessages = 0;

  void _addMessage() {
    setState(() {
      _newMessages++;
    });
  }

  void _clear() {
    setState(() {
      _newMessages = 0;
    });
  }

  @override
  Widget build(BuildContext context) {
    final languageCode =
        WidgetsBinding.instance.platformDispatcher.locale.languageCode;
    final isFrench = languageCode == 'fr';

    return Scaffold(
      body: Center(
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Text(newMessagesText(_newMessages, languageCode)),
            const SizedBox(height: 16),
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                ElevatedButton(
                  onPressed: _addMessage,
                  child: Text(isFrench ? 'Nouveau message' : 'New message'),
                ),
                const SizedBox(width: 8),
                TextButton(
                  onPressed: _clear,
                  child: Text(isFrench ? 'Effacer' : 'Clear'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Returns the status line for [count] in the phone's language.
///
/// Only English and French are supported; any other language falls back
/// to English.
String newMessagesText(int count, String languageCode) {
  if (languageCode == 'fr') {
    if (count == 0) return 'Aucun nouveau message';
    if (count == 1) return 'Vous avez 1 nouveau message';
    return 'Vous avez $count nouveaux messages';
  }

  if (count == 0) return 'No new messages';
  if (count == 1) return 'You have 1 new message';
  return 'You have $count new messages';
}
