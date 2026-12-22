import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

const _storageKey = 'notes';

class _Note {
  const _Note({required this.id, required this.text});

  final int id;
  final String text;

  Map<String, dynamic> toJson() => {'id': id, 'text': text};

  factory _Note.fromJson(Map<String, dynamic> json) =>
      _Note(id: json['id'] as int, text: json['text'] as String);
}

class Notes extends StatefulWidget {
  const Notes({super.key});

  @override
  State<Notes> createState() => _NotesState();
}

class _NotesState extends State<Notes> {
  final _controller = TextEditingController();
  // Newest note first.
  List<_Note> _notes = [];
  bool _loaded = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final prefs = await SharedPreferences.getInstance();
    final raw = prefs.getString(_storageKey);
    final notes = raw == null
        ? <_Note>[]
        : (jsonDecode(raw) as List)
              .map((e) => _Note.fromJson(e as Map<String, dynamic>))
              .toList();
    if (!mounted) return;
    setState(() {
      _notes = notes;
      _loaded = true;
    });
  }

  Future<void> _persist() async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(
      _storageKey,
      jsonEncode(_notes.map((n) => n.toJson()).toList()),
    );
  }

  Future<void> _save() async {
    final text = _controller.text.trim();
    if (text.isEmpty) return;
    setState(() {
      _notes.insert(
        0,
        _Note(id: DateTime.now().microsecondsSinceEpoch, text: text),
      );
    });
    _controller.clear();
    await _persist();
  }

  Future<void> _delete(_Note note) async {
    setState(() => _notes.remove(note));
    await _persist();
  }

  String get _countLabel {
    if (_notes.isEmpty) return 'No notes yet';
    if (_notes.length == 1) return '1 note';
    return '${_notes.length} notes';
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Notes')),
      body: !_loaded
          ? const Center(child: CircularProgressIndicator())
          : Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.all(16),
                  child: Row(
                    children: [
                      Expanded(
                        child: TextField(
                          controller: _controller,
                          decoration: const InputDecoration(
                            labelText: 'New note',
                            border: OutlineInputBorder(),
                          ),
                          onSubmitted: (_) => _save(),
                        ),
                      ),
                      const SizedBox(width: 8),
                      ElevatedButton(
                        onPressed: _save,
                        child: const Text('Save'),
                      ),
                    ],
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: Text(
                      _countLabel,
                      style: Theme.of(context).textTheme.titleSmall,
                    ),
                  ),
                ),
                const SizedBox(height: 8),
                Expanded(
                  child: ListView.builder(
                    itemCount: _notes.length,
                    itemBuilder: (context, index) {
                      final note = _notes[index];
                      return Dismissible(
                        key: ValueKey(note.id),
                        direction: DismissDirection.endToStart,
                        background: Container(
                          color: Colors.red,
                          alignment: Alignment.centerRight,
                          padding: const EdgeInsets.only(right: 16),
                          child: const Icon(Icons.delete, color: Colors.white),
                        ),
                        onDismissed: (_) => _delete(note),
                        child: ListTile(title: Text(note.text)),
                      );
                    },
                  ),
                ),
              ],
            ),
    );
  }
}
