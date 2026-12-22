import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;

const String loginUrl = 'https://api.example.com/login';

class LoginResult {
  const LoginResult({required this.name, required this.token});

  final String name;
  final String token;
}

enum LoginFailure { wrongDetails, other }

class LoginException implements Exception {
  const LoginException(this.failure);

  final LoginFailure failure;
}

/// Posts the credentials to [loginUrl].
///
/// Returns the signed-in user on HTTP 200. Throws [LoginException] with
/// [LoginFailure.wrongDetails] on HTTP 401, and with [LoginFailure.other] for
/// any other status, a malformed body, or no connection.
Future<LoginResult> login(
  String email,
  String password, {
  http.Client? client,
}) async {
  final httpClient = client ?? http.Client();
  try {
    final response = await httpClient
        .post(
          Uri.parse(loginUrl),
          headers: {'Content-Type': 'application/json'},
          body: jsonEncode({'email': email, 'password': password}),
        )
        .timeout(const Duration(seconds: 15));

    if (response.statusCode == 401) {
      throw const LoginException(LoginFailure.wrongDetails);
    }
    if (response.statusCode == 200) {
      final body = jsonDecode(response.body);
      if (body is Map && body['name'] is String && body['token'] is String) {
        return LoginResult(
          name: body['name'] as String,
          token: body['token'] as String,
        );
      }
    }
    throw const LoginException(LoginFailure.other);
  } on LoginException {
    rethrow;
  } on Exception {
    // SocketException, ClientException, TimeoutException, FormatException, ...
    throw const LoginException(LoginFailure.other);
  } finally {
    if (client == null) httpClient.close();
  }
}
