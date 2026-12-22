const BASE_URL = 'https://api.example.com';

export type RecipeSummary = {
  id: number;
  title: string;
  minutes: number;
};

export type RecipeDetail = {
  title: string;
  ingredients: string[];
  steps: string[];
};

async function getJson<T>(path: string, signal?: AbortSignal): Promise<T> {
  const response = await fetch(`${BASE_URL}${path}`, { signal });
  if (!response.ok) {
    throw new Error(`Request failed with status ${response.status}`);
  }
  return (await response.json()) as T;
}

export function fetchRecipes(signal?: AbortSignal): Promise<RecipeSummary[]> {
  return getJson<RecipeSummary[]>('/recipes', signal);
}

export function fetchRecipe(id: number | string, signal?: AbortSignal): Promise<RecipeDetail> {
  return getJson<RecipeDetail>(`/recipes/${encodeURIComponent(String(id))}`, signal);
}
