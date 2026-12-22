import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:likebounce/screens/photo_post.dart';

void main() {
  testWidgets('PhotoPost likes and unlikes', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(800, 1200);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(const MaterialApp(home: PhotoPost()));

    expect(find.text('12 likes'), findsOneWidget);
    expect(find.text('Like'), findsOneWidget);
    expect(find.text('Unlike'), findsNothing);

    await tester.tap(find.text('Like'));
    await tester.pump();
    // Mid-animation: the heart should be scaled above 1.0.
    await tester.pump(const Duration(milliseconds: 100));
    final heartScale = tester.widget<ScaleTransition>(
      find.ancestor(
        of: find.byIcon(Icons.favorite),
        matching: find.byType(ScaleTransition),
      ),
    );
    expect(heartScale.scale.value, greaterThan(1.0));

    await tester.pumpAndSettle();
    expect(find.text('13 likes'), findsOneWidget);
    expect(find.text('12 likes'), findsNothing);
    expect(find.text('Unlike'), findsOneWidget);
    expect(find.text('Like'), findsNothing);

    await tester.tap(find.text('Unlike'));
    await tester.pumpAndSettle();
    expect(find.text('12 likes'), findsOneWidget);
    expect(find.text('Like'), findsOneWidget);
    expect(find.text('Unlike'), findsNothing);
  });
}
