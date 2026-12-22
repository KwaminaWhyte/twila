import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:loginapi/screens/account.dart';
import 'package:loginapi/screens/login.dart';

Future<void> pumpLogin(WidgetTester tester, http.Client client) async {
  await tester.pumpWidget(MaterialApp(home: Login(client: client)));
}

Future<void> enterCredentials(WidgetTester tester) async {
  await tester.enterText(find.widgetWithText(TextField, 'Email'), 'a@b.com');
  await tester.enterText(find.widgetWithText(TextField, 'Password'), 'secret');
  await tester.pump();
}

void main() {
  testWidgets('Sign in is disabled until both fields have text', (tester) async {
    await pumpLogin(tester, MockClient((_) async => http.Response('', 500)));

    FilledButton button() =>
        tester.widget<FilledButton>(find.byType(FilledButton));

    expect(button().onPressed, isNull);

    await tester.enterText(find.widgetWithText(TextField, 'Email'), 'a@b.com');
    await tester.pump();
    expect(button().onPressed, isNull);

    await tester.enterText(find.widgetWithText(TextField, 'Password'), 'x');
    await tester.pump();
    expect(button().onPressed, isNotNull);
  });

  testWidgets('Password field is hidden', (tester) async {
    await pumpLogin(tester, MockClient((_) async => http.Response('', 500)));

    final password = tester.widget<TextField>(
      find.widgetWithText(TextField, 'Password'),
    );
    expect(password.obscureText, isTrue);
  });

  testWidgets('posts JSON credentials and opens Account on 200', (tester) async {
    late http.Request sent;
    final client = MockClient((request) async {
      sent = request;
      return http.Response(
        jsonEncode({'name': 'Ama', 'token': 't0k'}),
        200,
        headers: {'content-type': 'application/json'},
      );
    });
    await pumpLogin(tester, client);
    await enterCredentials(tester);

    await tester.tap(find.text('Sign in'));
    await tester.pumpAndSettle();

    expect(sent.method, 'POST');
    expect(sent.url.toString(), 'https://api.example.com/login');
    expect(jsonDecode(sent.body), {'email': 'a@b.com', 'password': 'secret'});
    expect(find.byType(Account), findsOneWidget);
    expect(find.text('Hi, Ama'), findsOneWidget);
  });

  testWidgets('shows Signing in… while waiting', (tester) async {
    final completer = Completer<http.Response>();
    await pumpLogin(tester, MockClient((_) => completer.future));
    await enterCredentials(tester);

    await tester.tap(find.text('Sign in'));
    await tester.pump();
    expect(find.text('Signing in…'), findsOneWidget);

    completer.complete(http.Response('', 401));
    await tester.pumpAndSettle();
    expect(find.text('Signing in…'), findsNothing);
    expect(find.text('Sign in'), findsOneWidget);
  });

  testWidgets('401 stays on screen with a wrong-details message', (tester) async {
    await pumpLogin(tester, MockClient((_) async => http.Response('', 401)));
    await enterCredentials(tester);

    await tester.tap(find.text('Sign in'));
    await tester.pumpAndSettle();

    expect(find.byType(Login), findsOneWidget);
    expect(find.text('Email or password is wrong'), findsOneWidget);
  });

  testWidgets('other statuses show the generic message', (tester) async {
    await pumpLogin(tester, MockClient((_) async => http.Response('', 500)));
    await enterCredentials(tester);

    await tester.tap(find.text('Sign in'));
    await tester.pumpAndSettle();

    expect(find.byType(Login), findsOneWidget);
    expect(find.text("Couldn't sign in. Try again."), findsOneWidget);
  });

  testWidgets('no connection shows the generic message', (tester) async {
    await pumpLogin(
      tester,
      MockClient((_) async => throw http.ClientException('offline')),
    );
    await enterCredentials(tester);

    await tester.tap(find.text('Sign in'));
    await tester.pumpAndSettle();

    expect(find.text("Couldn't sign in. Try again."), findsOneWidget);
  });
}
