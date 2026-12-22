import 'dart:async';

import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:offlinequeue/report_queue.dart';
import 'package:offlinequeue/screens/reports.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  testWidgets('shows All sent when nothing is waiting', (tester) async {
    final queue = ReportQueue(send: (_) async {});
    await tester.pumpWidget(
      MaterialApp(
        home: Reports(
          queue: queue,
          connectivityChanges: const Stream<List<ConnectivityResult>>.empty(),
        ),
      ),
    );
    await tester.runAsync(() => queue.load());
    await tester.pump();

    expect(find.text('All sent'), findsOneWidget);
    expect(find.text('What happened?'), findsOneWidget);
    expect(find.text('Send'), findsOneWidget);

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('keeps the report when offline and clears the field', (tester) async {
    final queue = ReportQueue(
      send: (_) async => throw Exception('no connection'),
    );
    await tester.pumpWidget(
      MaterialApp(
        home: Reports(
          queue: queue,
          connectivityChanges: const Stream<List<ConnectivityResult>>.empty(),
        ),
      ),
    );
    await tester.runAsync(() => queue.load());
    await tester.pump();

    await tester.enterText(find.byType(TextField), 'Bridge is flooded');
    await tester.tap(find.text('Send'));
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    await tester.pump();

    expect(find.text('1 waiting to send'), findsOneWidget);
    expect(find.text('All sent'), findsNothing);
    expect(tester.widget<TextField>(find.byType(TextField)).controller!.text, '');

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('sends a waiting report when connectivity returns', (tester) async {
    final sent = <String>[];
    var online = false;
    final connectivity = StreamController<List<ConnectivityResult>>();
    final queue = ReportQueue(
      send: (text) async {
        if (!online) throw Exception('no connection');
        sent.add(text);
      },
    );

    await tester.pumpWidget(
      MaterialApp(
        home: Reports(queue: queue, connectivityChanges: connectivity.stream),
      ),
    );
    await tester.runAsync(() => queue.load());

    await tester.enterText(find.byType(TextField), 'Tree down on road 4');
    await tester.tap(find.text('Send'));
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    await tester.pump();
    expect(find.text('1 waiting to send'), findsOneWidget);

    online = true;
    connectivity.add([ConnectivityResult.wifi]);
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await tester.pump();

    expect(sent, ['Tree down on road 4']);
    expect(find.text('All sent'), findsOneWidget);

    await tester.pumpWidget(const SizedBox());
    await tester.runAsync(() => connectivity.close());
  });
}
