import { useLocalSearchParams } from 'expo-router';

import { Welcome } from '../screens/Welcome';

export default function WelcomeRoute() {
  const { name } = useLocalSearchParams<{ name?: string }>();

  return <Welcome name={typeof name === 'string' ? name : ''} />;
}
