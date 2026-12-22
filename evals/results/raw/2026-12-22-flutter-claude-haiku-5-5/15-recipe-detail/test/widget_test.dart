import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:recipedetail/api.dart';
import 'package:recipedetail/screens/recipe_detail.dart';
import 'package:recipedetail/screens/recipes.dart';

const _summary = RecipeSummary(id: 1, title: 'Jollof rice', minutes: 45);

const _recipe = Recipe(
  title: 'Jollof rice',
  ingredients: ['2 cups rice'],
  steps: ['Wash the rice'],
);

void main() {
  testWidgets('Recipes lists title and minutes', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Recipes(loadRecipes: _loadSummaries),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Jollof rice'), findsOneWidget);
    expect(find.text('45 min'), findsOneWidget);
  });

  testWidgets('tapping a recipe opens its detail screen', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Recipes(
          loadRecipes: _loadSummaries,
          loadRecipe: _loadRecipe,
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Jollof rice'));
    await tester.pumpAndSettle();

    expect(find.byType(RecipeDetail), findsOneWidget);
    expect(find.text('Ingredients'), findsOneWidget);
    expect(find.text('2 cups rice'), findsOneWidget);
    expect(find.text('Steps'), findsOneWidget);
    expect(find.text('1. Wash the rice'), findsOneWidget);
  });

  testWidgets('RecipeDetail shows loading text until the recipe arrives', (
    tester,
  ) async {
    final completer = Completer<Recipe>();

    await tester.pumpWidget(
      MaterialApp(
        home: RecipeDetail(
          id: 1,
          loadRecipe: (_) => completer.future,
        ),
      ),
    );

    expect(find.text('Loading recipe…'), findsOneWidget);

    completer.complete(_recipe);
    await tester.pumpAndSettle();

    expect(find.text('Loading recipe…'), findsNothing);
    expect(find.text('Jollof rice'), findsWidgets);
    expect(find.text('1. Wash the rice'), findsOneWidget);
  });
}

Future<List<RecipeSummary>> _loadSummaries() async => [_summary];

Future<Recipe> _loadRecipe(int id) async => _recipe;
