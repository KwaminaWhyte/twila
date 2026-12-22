import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'package:favourites/main.dart';

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  testWidgets('tapping a product marks and unmarks it as a favourite',
      (WidgetTester tester) async {
    await tester.pumpWidget(const MyApp());
    await tester.pumpAndSettle();

    expect(find.text('Favourites (0)'), findsOneWidget);
    expect(find.byIcon(Icons.favorite), findsNothing);

    await tester.tap(find.text('Shea butter'));
    await tester.pumpAndSettle();
    expect(find.byIcon(Icons.favorite), findsOneWidget);
    expect(find.text('Favourites (1)'), findsOneWidget);

    await tester.tap(find.text('Shea butter'));
    await tester.pumpAndSettle();
    expect(find.byIcon(Icons.favorite), findsNothing);
    expect(find.text('Favourites (0)'), findsOneWidget);
  });

  testWidgets('favourites screen lists only favourited products',
      (WidgetTester tester) async {
    await tester.pumpWidget(const MyApp());
    await tester.pumpAndSettle();

    await tester.tap(find.text('Kente scarf'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Moringa tea'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Favourites (2)'));
    await tester.pumpAndSettle();

    // Only look inside the topmost (Favourites) screen.
    final favouritesScreen = find.byType(Scaffold).last;
    final listed = find.descendant(
      of: favouritesScreen,
      matching: find.byType(ListTile),
    );
    expect(listed, findsNWidgets(2));
    expect(
      find.descendant(
        of: favouritesScreen,
        matching: find.text('Kente scarf'),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: favouritesScreen,
        matching: find.text('Moringa tea'),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: favouritesScreen,
        matching: find.text('Cocoa powder'),
      ),
      findsNothing,
    );
    expect(find.text('No favourites yet'), findsNothing);
  });

  testWidgets('favourites screen shows empty message when none are saved',
      (WidgetTester tester) async {
    await tester.pumpWidget(const MyApp());
    await tester.pumpAndSettle();

    await tester.tap(find.text('Favourites (0)'));
    await tester.pumpAndSettle();

    expect(find.text('No favourites yet'), findsOneWidget);
  });

  testWidgets('favourites persist between launches',
      (WidgetTester tester) async {
    SharedPreferences.setMockInitialValues({
      'favourite_product_ids': ['cocoa_powder'],
    });

    await tester.pumpWidget(const MyApp());
    await tester.pumpAndSettle();

    expect(find.text('Favourites (1)'), findsOneWidget);
    expect(find.byIcon(Icons.favorite), findsOneWidget);
  });
}
