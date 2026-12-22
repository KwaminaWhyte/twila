import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Delivers one report's text. Throws if it could not be delivered.
typedef ReportSender = Future<void> Function(String text);

const _storageKey = 'pending_reports';

/// Reports that have not been delivered yet.
///
/// The list is saved to disk after every change, so reports survive the app
/// being closed. Call [load] once at start-up, then [flush] whenever a send
/// might succeed (new report, connection back, periodic retry).
class ReportQueue extends ChangeNotifier {
  ReportQueue({required this.send});

  final ReportSender send;
  final List<String> _pending = [];
  bool _flushing = false;
  bool _disposed = false;

  int get pendingCount => _pending.length;

  /// Loads the reports saved by an earlier run of the app.
  Future<void> load() async {
    final prefs = await SharedPreferences.getInstance();
    _pending
      ..clear()
      ..addAll(prefs.getStringList(_storageKey) ?? const []);
    _notify();
  }

  /// Adds a report to the end of the queue and saves it.
  Future<void> add(String text) async {
    _pending.add(text);
    _notify();
    await _save();
  }

  /// Sends waiting reports oldest first, removing each one once delivered.
  ///
  /// Stops at the first failure, so the remaining reports keep their order
  /// and wait for the next attempt. Calls while a flush is running are ignored.
  Future<void> flush() async {
    if (_flushing) return;
    _flushing = true;
    try {
      while (_pending.isNotEmpty) {
        try {
          await send(_pending.first);
        } catch (_) {
          return;
        }
        _pending.removeAt(0);
        _notify();
        await _save();
      }
    } finally {
      _flushing = false;
    }
  }

  Future<void> _save() async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.setStringList(_storageKey, List.of(_pending));
  }

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
