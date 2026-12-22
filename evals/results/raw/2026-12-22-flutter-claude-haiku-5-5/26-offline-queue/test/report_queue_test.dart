import 'package:flutter_test/flutter_test.dart';
import 'package:offlinequeue/report_queue.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  test('flush sends waiting reports oldest first and empties the queue', () async {
    final sent = <String>[];
    final queue = ReportQueue(send: (text) async => sent.add(text));
    await queue.load();

    await queue.add('first');
    await queue.add('second');
    expect(queue.pendingCount, 2);

    await queue.flush();

    expect(sent, ['first', 'second']);
    expect(queue.pendingCount, 0);
  });

  test('flush stops at the first failure and keeps the rest', () async {
    var attempts = 0;
    final queue = ReportQueue(
      send: (text) async {
        attempts++;
        throw Exception('offline');
      },
    );
    await queue.load();
    await queue.add('a');
    await queue.add('b');

    await queue.flush();

    expect(attempts, 1);
    expect(queue.pendingCount, 2);
  });

  test('reports saved by one queue are still waiting after a restart', () async {
    final first = ReportQueue(send: (_) async => throw Exception('offline'));
    await first.load();
    await first.add('saved before closing');
    first.dispose();

    final sent = <String>[];
    final restarted = ReportQueue(send: (text) async => sent.add(text));
    await restarted.load();
    expect(restarted.pendingCount, 1);

    await restarted.flush();
    expect(sent, ['saved before closing']);
    expect(restarted.pendingCount, 0);
  });
}
