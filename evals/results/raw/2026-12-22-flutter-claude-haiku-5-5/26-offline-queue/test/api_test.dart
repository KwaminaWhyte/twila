import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:offlinequeue/api.dart';

void main() {
  test('postReport sends the text as JSON to the reports endpoint', () async {
    late http.Request captured;
    final client = MockClient((request) async {
      captured = request;
      return http.Response('', 201);
    });

    await postReport('Road closed at the bridge', client: client);

    expect(captured.method, 'POST');
    expect(captured.url.toString(), 'https://api.example.com/reports');
    expect(captured.headers['Content-Type'], 'application/json');
    expect(jsonDecode(captured.body), {'text': 'Road closed at the bridge'});
  });

  test('postReport throws when the server does not answer 2xx', () async {
    final client = MockClient((_) async => http.Response('oops', 500));

    expect(
      () => postReport('x', client: client),
      throwsA(isA<ReportRejectedException>()),
    );
  });
}
