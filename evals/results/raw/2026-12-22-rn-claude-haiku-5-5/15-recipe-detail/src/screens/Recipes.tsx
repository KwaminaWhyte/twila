import { useEffect, useState } from 'react';
import { ActivityIndicator, FlatList, Pressable, StyleSheet, Text, View } from 'react-native';
import { router } from 'expo-router';

import { fetchRecipes, type RecipeSummary } from '../api/recipes';

export function Recipes() {
  const [recipes, setRecipes] = useState<RecipeSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    fetchRecipes(controller.signal)
      .then(setRecipes)
      .catch((e: unknown) => {
        if (controller.signal.aborted) return;
        setError(e instanceof Error ? e.message : 'Unknown error');
      });
    return () => controller.abort();
  }, []);

  if (error) {
    return (
      <View style={styles.center}>
        <Text>{error}</Text>
      </View>
    );
  }

  if (!recipes) {
    return (
      <View style={styles.center}>
        <ActivityIndicator />
      </View>
    );
  }

  return (
    <FlatList
      data={recipes}
      keyExtractor={(item) => String(item.id)}
      contentContainerStyle={styles.list}
      renderItem={({ item }) => (
        <Pressable
          accessibilityRole="button"
          onPress={() => router.push(`/recipes/${item.id}`)}
          style={({ pressed }) => [styles.row, pressed && styles.rowPressed]}>
          <Text style={styles.title}>{item.title}</Text>
          <Text style={styles.minutes}>{`${item.minutes} min`}</Text>
        </Pressable>
      )}
    />
  );
}

export default Recipes;

const styles = StyleSheet.create({
  center: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    padding: 16,
  },
  list: {
    paddingVertical: 8,
  },
  row: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    paddingHorizontal: 16,
    paddingVertical: 14,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#ccc',
  },
  rowPressed: {
    backgroundColor: '#f2f2f2',
  },
  title: {
    fontSize: 17,
    fontWeight: '600',
    flexShrink: 1,
    marginRight: 12,
  },
  minutes: {
    fontSize: 15,
    color: '#666',
  },
});
