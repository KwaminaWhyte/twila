// The same screen as bench/chat.twl: 2,000 messages in a list that opens
// at the newest one, a reply arriving every second, and a field to send
// your own.
import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// Tells the benchmark when the first frame with content is drawn
/// (Android `Fully drawn`, iOS "Bench: content in N ms").
void contentDrawn() {
  WidgetsBinding.instance.addPostFrameCallback((_) {
    const MethodChannel('bench').invokeMethod('contentDrawn');
  });
}

void main() {
  runApp(const ChatApp());
  contentDrawn();
}

class Message {
  const Message(this.id, this.text, this.mine, this.sent);
  final int id;
  final String text;
  final bool mine;
  final DateTime sent;
}

const lines = [
  'Are you coming to the meeting?',
  "I'm on my way, traffic on the Spintex road",
  'Okay, no wahala. We start at 10',
  'Did you see the new designs? The colours are much better now',
  'Send me the link when you get a minute',
  'Chale, the rain this morning!',
  'Lunch at the usual place?',
  "Yes please, I'm starving",
];

/// `count` messages, a minute apart, ending now.
List<Message> history(int count) {
  final now = DateTime.now();
  return [
    for (var i = 0; i < count; i++)
      Message(
        i,
        '${lines[i % lines.length]} (${i + 1})',
        i % 3 == 0,
        now.add(Duration(minutes: i - count)),
      ),
  ];
}

String two(int n) => n < 10 ? '0$n' : '$n';

class ChatApp extends StatelessWidget {
  const ChatApp({super.key});

  @override
  Widget build(BuildContext context) =>
      const MaterialApp(title: 'Chat', home: Chat());
}

class Chat extends StatefulWidget {
  const Chat({super.key});

  @override
  State<Chat> createState() => _ChatState();
}

class _ChatState extends State<Chat> {
  final messages = history(2000);
  final draft = TextEditingController();
  var arrived = 0;
  Timer? timer;

  @override
  void initState() {
    super.initState();
    draft.addListener(() => setState(() {}));
    // One message a second, as the benchmark asks.
    timer = Timer.periodic(const Duration(seconds: 1), (_) {
      arrived += 1;
      add(lines[arrived % lines.length], false);
    });
  }

  @override
  void dispose() {
    timer?.cancel();
    draft.dispose();
    super.dispose();
  }

  void add(String text, bool mine) => setState(
    () => messages.add(Message(messages.length, text, mine, DateTime.now())),
  );

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: const Color(0xFFECE5DD),
      appBar: AppBar(
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text('Ama Mensah'),
            Text(
              '${messages.length} messages',
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ],
        ),
      ),
      body: Column(
        children: [
          Expanded(
            // Reversed: it opens at the newest message.
            child: ListView.builder(
              reverse: true,
              itemCount: messages.length,
              itemBuilder: (context, i) =>
                  Bubble(message: messages[messages.length - 1 - i]),
            ),
          ),
          SafeArea(
            top: false,
            child: Padding(
              padding: const EdgeInsets.all(8),
              child: Row(
                spacing: 8,
                children: [
                  Expanded(
                    child: TextField(
                      controller: draft,
                      decoration: const InputDecoration(hintText: 'Message'),
                    ),
                  ),
                  TextButton(
                    onPressed: draft.text.trim().isEmpty
                        ? null
                        : () {
                            add(draft.text.trim(), true);
                            draft.clear();
                          },
                    child: const Text('Send'),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class Bubble extends StatelessWidget {
  const Bubble({super.key, required this.message});
  final Message message;

  @override
  Widget build(BuildContext context) {
    final m = message;
    return Padding(
      padding: const EdgeInsets.all(4),
      child: Row(
        mainAxisAlignment: m.mine
            ? MainAxisAlignment.end
            : MainAxisAlignment.start,
        children: [
          Flexible(
            child: Container(
              padding: const EdgeInsets.all(8),
              decoration: BoxDecoration(
                color: m.mine ? const Color(0xFFDCF8C6) : Colors.white,
                borderRadius: BorderRadius.circular(10),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 2,
                children: [
                  Text(m.text),
                  Text(
                    '${two(m.sent.hour)}:${two(m.sent.minute)}',
                    style: const TextStyle(fontSize: 12),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
