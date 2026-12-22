import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

import 'package:loadmore/api.dart';
import 'package:loadmore/screens/posts.dart';

/// Builds a fake API whose responses are chosen by the requested page.
BlogApi fakeApi(Map<int, Map<String, dynamic>> pages, List<int> requested) {
  final client = MockClient((request) async {
    final page = int.parse(request.url.queryParameters['page']!);
    requested.add(page);
    return http.Response(jsonEncode(pages[page]), 200);
  });
  return BlogApi(client: client);
}

Future<void> pumpPosts(WidgetTester tester, BlogApi api) async {
  await tester.pumpWidget(MaterialApp(home: Posts(api: api)));
  await tester.pumpAndSettle();
}

void main() {
  final page1 = {
    'posts': [
      {'id': 1, 'title': 'Hello'},
      {'id': 2, 'title': 'Second'},
    ],
    'hasMore': true,
  };
  final page2 = {
    'posts': [
      {'id': 3, 'title': 'Third'},
    ],
    'hasMore': false,
  };

  testWidgets('shows page 1 titles and a Load more button', (tester) async {
    final requested = <int>[];
    await pumpPosts(tester, fakeApi({1: page1}, requested));

    expect(requested, [1]);
    expect(find.text('Hello'), findsOneWidget);
    expect(find.text('Second'), findsOneWidget);
    expect(find.text('Load more'), findsOneWidget);
    expect(find.text("That's everything"), findsNothing);
  });

  testWidgets('Load more appends the next page below the others', (
    tester,
  ) async {
    final requested = <int>[];
    await pumpPosts(tester, fakeApi({1: page1, 2: page2}, requested));

    await tester.tap(find.text('Load more'));
    await tester.pumpAndSettle();

    expect(requested, [1, 2]);
    expect(find.text('Hello'), findsOneWidget);
    expect(find.text('Second'), findsOneWidget);
    expect(find.text('Third'), findsOneWidget);
    expect(find.text('Load more'), findsNothing);
    expect(find.text("That's everything"), findsOneWidget);
  });

  testWidgets('hasMore false hides the button and shows the end message', (
    tester,
  ) async {
    final requested = <int>[];
    await pumpPosts(
      tester,
      fakeApi({
        1: {
          'posts': [
            {'id': 1, 'title': 'Only'},
          ],
          'hasMore': false,
        },
      }, requested),
    );

    expect(find.text('Only'), findsOneWidget);
    expect(find.text('Load more'), findsNothing);
    expect(find.text("That's everything"), findsOneWidget);
  });
}
