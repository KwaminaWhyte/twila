import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:expandanswer/screens/faq.dart';

void main() {
  testWidgets('Faq shows and hides the refund answer', (tester) async {
    await tester.pumpWidget(const MaterialApp(home: Faq()));

    CrossFadeState answerState() => tester
        .widget<AnimatedCrossFade>(find.byType(AnimatedCrossFade))
        .crossFadeState;

    expect(find.text('How do refunds work?'), findsOneWidget);
    expect(find.text('Show answer'), findsOneWidget);
    expect(find.text('Hide answer'), findsNothing);
    expect(answerState(), CrossFadeState.showFirst);

    await tester.tap(find.text('Show answer'));
    await tester.pumpAndSettle();

    expect(find.text('Hide answer'), findsOneWidget);
    expect(find.text('Show answer'), findsNothing);
    expect(answerState(), CrossFadeState.showSecond);
    expect(find.text('Refunds reach your account within 3 days.'), findsOneWidget);

    await tester.tap(find.text('Hide answer'));
    await tester.pumpAndSettle();

    expect(find.text('Show answer'), findsOneWidget);
    expect(find.text('Hide answer'), findsNothing);
    expect(answerState(), CrossFadeState.showFirst);
  });
}
