import { useLocalSearchParams } from 'expo-router';

import { RecipeDetail } from '../../screens/RecipeDetail';

export default function RecipeDetailRoute() {
  const { id } = useLocalSearchParams<{ id: string }>();
  return <RecipeDetail id={id} />;
}
