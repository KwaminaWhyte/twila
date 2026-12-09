Two screens for a recipe app:

1. `Recipes` loads `GET https://api.example.com/recipes`: `[{"id": 1, "title": "Jollof rice", "minutes": 45}]`. Each row shows the title and "45 min".
2. Tapping a row opens `RecipeDetail` for that recipe, which loads `GET https://api.example.com/recipes/1`: `{"title": "Jollof rice", "ingredients": ["2 cups rice"], "steps": ["Wash the rice"]}`. It shows the title, an "Ingredients" heading with each ingredient, and a "Steps" heading with the steps numbered ("1. Wash the rice"). While it loads, show "Loading recipe…".

Canned answers are in `mocks/`.
