import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:pluralinbox/screens/inbox.dart';

void main() {
  group('Inbox plural text', () {
    test('English', () {
      expect(newMessagesText(0, 'en'), 'No new messages');
      expect(newMessagesText(1, 'en'), 'You have 1 new message');
      expect(newMessagesText(3, 'en'), 'You have 3 new messages');
    });

    test('French', () {
      expect(newMessagesText(0, 'fr'), 'Aucun nouveau message');
      expect(newMessagesText(1, 'fr'), 'Vous avez 1 nouveau message');
      expect(newMessagesText(3, 'fr'), 'Vous avez 3 nouveaux messages');
    });
  });

  testWidgets('English: add and clear', (tester) async {
    await tester.pumpWidget(const MaterialApp(home: Inbox()));

    expect(find.text('No new messages'), findsOneWidget);

    await tester.tap(find.text('New message'));
    await tester.pump();
    expect(find.text('You have 1 new message'), findsOneWidget);

    await tester.tap(find.text('New message'));
    await tester.pump();
    expect(find.text('You have 2 new messages'), findsOneWidget);

    await tester.tap(find.text('Clear'));
    await tester.pump();
    expect(find.text('No new messages'), findsOneWidget);
  });

  testWidgets('French phone: labels and plurals', (tester) async {
    tester.platformDispatcher.localeTestValue = const Locale('fr', 'FR');
    addTearDown(tester.platformDispatcher.clearLocaleTestValue);

    await tester.pumpWidget(const MaterialApp(home: Inbox()));

    expect(find.text('Aucun nouveau message'), findsOneWidget);

    await tester.tap(find.text('Nouveau message'));
    await tester.pump();
    expect(find.text('Vous avez 1 nouveau message'), findsOneWidget);

    await tester.tap(find.text('Nouveau message'));
    await tester.tap(find.text('Nouveau message'));
    await tester.pump();
    expect(find.text('Vous avez 3 nouveaux messages'), findsOneWidget);

    await tester.tap(find.text('Effacer'));
    await tester.pump();
    expect(find.text('Aucun nouveau message'), findsOneWidget);
  });
}
