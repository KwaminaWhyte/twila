import 'dart:convert';

import 'package:http/http.dart' as http;

const reportsUrl = 'https://api.example.com/reports';

/// Thrown when the server answers with a status other than 2xx.
class ReportRejectedException implements Exception {
  const ReportRejectedException(this.statusCode);

  final int statusCode;

  @override
  String toString() => 'ReportRejectedException: HTTP $statusCode';
}

/// Posts one report as `{"text": "..."}`.
///
/// Throws if the request cannot be made (for example, no connection), times
/// out, or the server does not answer with a 2xx status.
Future<void> postReport(String text, {required http.Client client}) async {
  final response = await client
      .post(
        Uri.parse(reportsUrl),
        headers: {'Content-Type': 'application/json'},
        body: jsonEncode({'text': text}),
      )
      .timeout(const Duration(seconds: 20));

  if (response.statusCode < 200 || response.statusCode >= 300) {
    throw ReportRejectedException(response.statusCode);
  }
}
