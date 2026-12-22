import 'package:material_ui/material_ui.dart';

import '../api.dart';
import 'recipe_detail.dart';

/// Lists all recipes. Tapping a row opens [RecipeDetail] for that recipe.
class Recipes extends StatefulWidget {
  const Recipes({super.key, this.loadRecipes, this.loadRecipe});

  /// Overridable loaders, default to the real API. Mainly for tests.
  final Future<List<RecipeSummary>> Function()? loadRecipes;
  final Future<Recipe> Function(int id)? loadRecipe;

  @override
  State<Recipes> createState() => _RecipesState();
}

class _RecipesState extends State<Recipes> {
  late Future<List<RecipeSummary>> _recipes;

  @override
  void initState() {
    super.initState();
    _recipes = (widget.loadRecipes ?? fetchRecipes)();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Recipes')),
      body: FutureBuilder<List<RecipeSummary>>(
        future: _recipes,
        builder: (context, snapshot) {
          if (snapshot.connectionState != ConnectionState.done) {
            return const Center(child: CircularProgressIndicator());
          }
          if (snapshot.hasError) {
            return const Center(child: Text('Could not load recipes.'));
          }
          final recipes = snapshot.data ?? const <RecipeSummary>[];
          return ListView.builder(
            itemCount: recipes.length,
            itemBuilder: (context, index) {
              final recipe = recipes[index];
              return ListTile(
                title: Text(recipe.title),
                subtitle: Text('${recipe.minutes} min'),
                onTap: () {
                  Navigator.of(context).push(
                    MaterialPageRoute(
                      builder: (_) => RecipeDetail(
                        id: recipe.id,
                        loadRecipe: widget.loadRecipe,
                      ),
                    ),
                  );
                },
              );
            },
          );
        },
      ),
    );
  }
}
