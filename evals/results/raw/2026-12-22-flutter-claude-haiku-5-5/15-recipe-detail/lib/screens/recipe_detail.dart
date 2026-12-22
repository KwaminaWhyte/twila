import 'package:material_ui/material_ui.dart';

import '../api.dart';

/// Shows one recipe: its title, ingredients and numbered steps.
class RecipeDetail extends StatefulWidget {
  const RecipeDetail({super.key, required this.id, this.loadRecipe});

  final int id;

  /// Overridable loader, defaults to [fetchRecipe]. Mainly for tests.
  final Future<Recipe> Function(int id)? loadRecipe;

  @override
  State<RecipeDetail> createState() => _RecipeDetailState();
}

class _RecipeDetailState extends State<RecipeDetail> {
  late Future<Recipe> _recipe;

  @override
  void initState() {
    super.initState();
    _recipe = (widget.loadRecipe ?? fetchRecipe)(widget.id);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Recipe')),
      body: FutureBuilder<Recipe>(
        future: _recipe,
        builder: (context, snapshot) {
          if (snapshot.connectionState != ConnectionState.done) {
            return const Center(child: Text('Loading recipe…'));
          }
          if (snapshot.hasError) {
            return const Center(child: Text('Could not load recipe.'));
          }
          final recipe = snapshot.data!;
          return ListView(
            padding: const EdgeInsets.all(16),
            children: [
              Text(
                recipe.title,
                style: Theme.of(context).textTheme.headlineSmall,
              ),
              const SizedBox(height: 16),
              Text(
                'Ingredients',
                style: Theme.of(context).textTheme.titleMedium,
              ),
              const SizedBox(height: 8),
              for (final ingredient in recipe.ingredients)
                Padding(
                  padding: const EdgeInsets.only(bottom: 4),
                  child: Text(ingredient),
                ),
              const SizedBox(height: 16),
              Text(
                'Steps',
                style: Theme.of(context).textTheme.titleMedium,
              ),
              const SizedBox(height: 8),
              for (var i = 0; i < recipe.steps.length; i++)
                Padding(
                  padding: const EdgeInsets.only(bottom: 4),
                  child: Text('${i + 1}. ${recipe.steps[i]}'),
                ),
            ],
          );
        },
      ),
    );
  }
}
