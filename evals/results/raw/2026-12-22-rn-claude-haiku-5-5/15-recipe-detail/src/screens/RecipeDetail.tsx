import { useEffect, useState } from 'react';
import { ActivityIndicator, ScrollView, StyleSheet, Text, View } from 'react-native';
import { useNavigation } from 'expo-router';

import { fetchRecipe, type RecipeDetail as RecipeDetailData } from '../api/recipes';

export type RecipeDetailProps = {
  id: number | string;
};

export function RecipeDetail({ id }: RecipeDetailProps) {
  const navigation = useNavigation();
  const [recipe, setRecipe] = useState<RecipeDetailData | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    setRecipe(null);
    setError(null);
    fetchRecipe(id, controller.signal)
      .then((data) => {
        setRecipe(data);
        navigation.setOptions({ title: data.title });
      })
      .catch((e: unknown) => {
        if (controller.signal.aborted) return;
        setError(e instanceof Error ? e.message : 'Unknown error');
      });
    return () => controller.abort();
  }, [id, navigation]);

  if (error) {
    return (
      <View style={styles.center}>
        <Text>{error}</Text>
      </View>
    );
  }

  if (!recipe) {
    return (
      <View style={styles.center}>
        <ActivityIndicator />
        <Text style={styles.loading}>Loading recipe…</Text>
      </View>
    );
  }

  return (
    <ScrollView contentContainerStyle={styles.content}>
      <Text style={styles.title}>{recipe.title}</Text>

      <Text style={styles.heading}>Ingredients</Text>
      {recipe.ingredients.map((ingredient, index) => (
        <Text key={`ingredient-${index}`} style={styles.item}>
          {ingredient}
        </Text>
      ))}

      <Text style={styles.heading}>Steps</Text>
      {recipe.steps.map((step, index) => (
        <Text key={`step-${index}`} style={styles.item}>
          {`${index + 1}. ${step}`}
        </Text>
      ))}
    </ScrollView>
  );
}

export default RecipeDetail;

const styles = StyleSheet.create({
  center: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    padding: 16,
  },
  loading: {
    marginTop: 12,
    fontSize: 15,
    color: '#666',
  },
  content: {
    padding: 16,
    paddingBottom: 32,
  },
  title: {
    fontSize: 26,
    fontWeight: '700',
    marginBottom: 16,
  },
  heading: {
    fontSize: 20,
    fontWeight: '600',
    marginTop: 16,
    marginBottom: 8,
  },
  item: {
    fontSize: 16,
    lineHeight: 24,
    marginBottom: 6,
  },
});
