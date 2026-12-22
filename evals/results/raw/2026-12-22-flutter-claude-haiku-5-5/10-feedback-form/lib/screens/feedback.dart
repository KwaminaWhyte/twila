import 'package:material_ui/material_ui.dart' hide Feedback;

import '../api.dart';

/// Sends a rating and comment. Defaults to the real API call in `api.dart`;
/// tests can pass a fake.
typedef SendFeedback =
    Future<void> Function({required int rating, required String comment});

class Feedback extends StatefulWidget {
  const Feedback({super.key, this.send = sendFeedback});

  final SendFeedback send;

  @override
  State<Feedback> createState() => _FeedbackState();
}

class _FeedbackState extends State<Feedback> {
  final TextEditingController _controller = TextEditingController();
  int? _rating;
  bool _sending = false;
  bool _sent = false;
  bool _failed = false;

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _pickRating(int rating) {
    setState(() => _rating = rating);
  }

  Future<void> _submit() async {
    final rating = _rating;
    if (rating == null || _sending) return;

    setState(() {
      _sending = true;
      _failed = false;
    });

    var succeeded = false;
    try {
      await widget.send(rating: rating, comment: _controller.text);
      succeeded = true;
    } catch (_) {
      succeeded = false;
    }

    if (!mounted) return;
    setState(() {
      _sending = false;
      _sent = succeeded;
      _failed = !succeeded;
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Feedback')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: _sent
            ? Center(
                child: Text(
                  'Thanks for your feedback!',
                  style: Theme.of(context).textTheme.titleLarge,
                  textAlign: TextAlign.center,
                ),
              )
            : _buildForm(context),
      ),
    );
  }

  Widget _buildForm(BuildContext context) {
    final rating = _rating;
    final colorScheme = Theme.of(context).colorScheme;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceEvenly,
          children: [
            for (var i = 1; i <= 5; i++)
              rating == i
                  ? FilledButton(
                      onPressed: _sending ? null : () => _pickRating(i),
                      child: Text('$i'),
                    )
                  : OutlinedButton(
                      onPressed: _sending ? null : () => _pickRating(i),
                      child: Text('$i'),
                    ),
          ],
        ),
        if (rating != null) ...[
          const SizedBox(height: 12),
          Text('Your rating: $rating', textAlign: TextAlign.center),
        ],
        const SizedBox(height: 16),
        TextField(
          controller: _controller,
          minLines: 4,
          maxLines: 8,
          keyboardType: TextInputType.multiline,
          decoration: const InputDecoration(
            hintText: 'Tell us more',
            border: OutlineInputBorder(),
            alignLabelWithHint: true,
          ),
        ),
        const SizedBox(height: 16),
        if (_failed) ...[
          Text(
            "Couldn't send. Try again.",
            style: TextStyle(color: colorScheme.error),
            textAlign: TextAlign.center,
          ),
          const SizedBox(height: 12),
        ],
        FilledButton(
          onPressed: rating == null || _sending ? null : _submit,
          child: const Text('Send'),
        ),
      ],
    );
  }
}
