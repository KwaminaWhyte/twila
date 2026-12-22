import 'package:material_ui/material_ui.dart';

/// A contact form with accessible labels, hints and validation messages.
///
/// Validation errors are merged with their field so screen readers announce
/// the field and its error together. When validation fails, focus moves to
/// the first invalid field so the error is read straight away.
class ContactUs extends StatefulWidget {
  const ContactUs({super.key});

  @override
  State<ContactUs> createState() => _ContactUsState();
}

class _ContactUsState extends State<ContactUs> {
  static final RegExp _emailPattern = RegExp(r'^[^@\s]+@[^@\s]+$');

  final TextEditingController _emailController = TextEditingController();
  final TextEditingController _messageController = TextEditingController();
  final FocusNode _emailFocus = FocusNode();
  final FocusNode _messageFocus = FocusNode();

  String? _emailError;
  String? _messageError;
  bool _submitted = false;
  bool _sent = false;

  @override
  void dispose() {
    _emailController.dispose();
    _messageController.dispose();
    _emailFocus.dispose();
    _messageFocus.dispose();
    super.dispose();
  }

  String? _validateEmail(String value) {
    return _emailPattern.hasMatch(value.trim()) ? null : 'Enter a valid email';
  }

  String? _validateMessage(String value) {
    return value.trim().isEmpty ? 'Write a message' : null;
  }

  void _onInputChanged() {
    setState(() {
      _sent = false;
      if (_submitted) {
        _emailError = _validateEmail(_emailController.text);
        _messageError = _validateMessage(_messageController.text);
      }
    });
  }

  void _send() {
    setState(() {
      _submitted = true;
      _emailError = _validateEmail(_emailController.text);
      _messageError = _validateMessage(_messageController.text);
      _sent = _emailError == null && _messageError == null;
    });

    if (_emailError != null) {
      _emailFocus.requestFocus();
    } else if (_messageError != null) {
      _messageFocus.requestFocus();
    }
  }

  @override
  Widget build(BuildContext context) {
    final ColorScheme colors = Theme.of(context).colorScheme;

    return Scaffold(
      appBar: AppBar(title: const Text('Contact us')),
      body: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            MergeSemantics(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  TextField(
                    controller: _emailController,
                    focusNode: _emailFocus,
                    keyboardType: TextInputType.emailAddress,
                    autofillHints: const [AutofillHints.email],
                    textInputAction: TextInputAction.next,
                    onChanged: (_) => _onInputChanged(),
                    decoration: const InputDecoration(
                      labelText: 'Your email',
                      border: OutlineInputBorder(),
                    ),
                  ),
                  if (_emailError != null)
                    Padding(
                      padding: const EdgeInsets.only(top: 4, left: 12),
                      child: Text(
                        _emailError!,
                        style: TextStyle(color: colors.error),
                      ),
                    ),
                ],
              ),
            ),
            const SizedBox(height: 16),
            MergeSemantics(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  TextField(
                    controller: _messageController,
                    focusNode: _messageFocus,
                    keyboardType: TextInputType.multiline,
                    minLines: 4,
                    maxLines: null,
                    onChanged: (_) => _onInputChanged(),
                    decoration: const InputDecoration(
                      labelText: 'Message',
                      alignLabelWithHint: true,
                      border: OutlineInputBorder(),
                    ),
                  ),
                  if (_messageError != null)
                    Padding(
                      padding: const EdgeInsets.only(top: 4, left: 12),
                      child: Text(
                        _messageError!,
                        style: TextStyle(color: colors.error),
                      ),
                    ),
                ],
              ),
            ),
            const SizedBox(height: 16),
            Semantics(
              hint: 'Sends your message to our support team',
              child: ElevatedButton(
                onPressed: _send,
                child: const Text('Send'),
              ),
            ),
            if (_sent) ...[
              const SizedBox(height: 16),
              Semantics(
                liveRegion: true,
                child: const Text('Message sent'),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
