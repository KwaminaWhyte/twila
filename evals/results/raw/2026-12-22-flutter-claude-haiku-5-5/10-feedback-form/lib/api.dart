import 'dart:convert';

import 'package:http/http.dart' as http;

const String feedbackUrl = 'https://api.example.com/feedback';

/// Posts a feedback rating and comment to the API.
///
/// Throws an [Exception] if the request fails or the server responds with a
/// non-2xx status code.
Future<void> sendFeedback({
  required int rating,
  required String comment,
}) async {
  final response = await http.post(
    Uri.parse(feedbackUrl),
    headers: {'Content-Type': 'application/json'},
    body: jsonEncode({'rating': rating, 'comment': comment}),
  );

  if (response.statusCode < 200 || response.statusCode >= 300) {
    throw Exception('Feedback request failed: ${response.statusCode}');
  }
}
