import 'dart:async';

import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:offlinequeue/api.dart';
import 'package:offlinequeue/report_queue.dart';

class Reports extends StatefulWidget {
  const Reports({super.key, this.queue, this.connectivityChanges});

  /// Injected by tests. When null, the screen uses a real queue that posts to
  /// the reports API.
  final ReportQueue? queue;

  /// Injected by tests. When null, the screen listens to [Connectivity].
  final Stream<List<ConnectivityResult>>? connectivityChanges;

  @override
  State<Reports> createState() => _ReportsState();
}

class _ReportsState extends State<Reports> {
  static const _retryInterval = Duration(seconds: 30);

  final _controller = TextEditingController();
  final _client = http.Client();
  late final ReportQueue _queue;
  late final StreamSubscription<List<ConnectivityResult>> _connectivitySub;
  late final Timer _retryTimer;

  @override
  void initState() {
    super.initState();
    _queue =
        widget.queue ??
        ReportQueue(send: (text) => postReport(text, client: _client));
    _connectivitySub =
        (widget.connectivityChanges ?? Connectivity().onConnectivityChanged)
            .listen(_onConnectivityChanged);
    // Retries reports that failed while the phone still reported a connection.
    _retryTimer = Timer.periodic(_retryInterval, (_) => _queue.flush());
    unawaited(_start());
  }

  /// Reloads reports saved before the app was closed, then sends them.
  Future<void> _start() async {
    await _queue.load();
    await _queue.flush();
  }

  void _onConnectivityChanged(List<ConnectivityResult> results) {
    if (results.any((result) => result != ConnectivityResult.none)) {
      unawaited(_queue.flush());
    }
  }

  Future<void> _send() async {
    final text = _controller.text.trim();
    _controller.clear();
    if (text.isEmpty) return;
    await _queue.add(text);
    unawaited(_queue.flush());
  }

  @override
  void dispose() {
    _retryTimer.cancel();
    unawaited(_connectivitySub.cancel());
    _controller.dispose();
    _client.close();
    // Only dispose the queue if this screen created it.
    if (widget.queue == null) _queue.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Reports')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: ListenableBuilder(
          listenable: _queue,
          builder: (context, _) {
            final waiting = _queue.pendingCount;
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                TextField(
                  controller: _controller,
                  minLines: 5,
                  maxLines: 10,
                  decoration: const InputDecoration(
                    labelText: 'What happened?',
                    alignLabelWithHint: true,
                    border: OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 12),
                FilledButton(onPressed: _send, child: const Text('Send')),
                const SizedBox(height: 16),
                Text(
                  waiting == 0 ? 'All sent' : '$waiting waiting to send',
                  textAlign: TextAlign.center,
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}
