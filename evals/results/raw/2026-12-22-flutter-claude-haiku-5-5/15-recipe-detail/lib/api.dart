import 'dart:convert';

import 'package:http/http.dart' as http;

const String apiBaseUrl = 'https://api.example.com';

/// One row of the `GET /recipes` list.
class RecipeSummary {
  const RecipeSummary({
    required this.id,
    required this.title,
    required this.minutes,
  });

  factory RecipeSummary.fromJson(Map<String, dynamic> json) {
    return RecipeSummary(
      id: json['id'] as int,
      title: json['title'] as String,
      minutes: json['minutes'] as int,
    );
  }

  final int id;
  final String title;
  final int minutes;
}

/// The full recipe returned by `GET /recipes/{id}`.
class Recipe {
  const Recipe({
    required this.title,
    required this.ingredients,
    required this.steps,
  });

  factory Recipe.fromJson(Map<String, dynamic> json) {
    return Recipe(
      title: json['title'] as String,
      ingredients: (json['ingredients'] as List<dynamic>).cast<String>(),
      steps: (json['steps'] as List<dynamic>).cast<String>(),
    );
  }

  final String title;
  final List<String> ingredients;
  final List<String> steps;
}

Future<dynamic> _getJson(String path) async {
  final response = await http.get(Uri.parse('$apiBaseUrl$path'));
  if (response.statusCode != 200) {
    throw http.ClientException(
      'Request to $path failed with status ${response.statusCode}',
    );
  }
  return jsonDecode(response.body);
}

/// Loads the recipe list from `GET /recipes`.
Future<List<RecipeSummary>> fetchRecipes() async {
  final list = await _getJson('/recipes') as List<dynamic>;
  return list
      .map((item) => RecipeSummary.fromJson(item as Map<String, dynamic>))
      .toList();
}

/// Loads one recipe from `GET /recipes/{id}`.
Future<Recipe> fetchRecipe(int id) async {
  final json = await _getJson('/recipes/$id') as Map<String, dynamic>;
  return Recipe.fromJson(json);
}
