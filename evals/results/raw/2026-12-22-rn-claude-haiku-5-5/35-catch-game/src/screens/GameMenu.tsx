import { useCallback, useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { useFocusEffect, useRouter } from 'expo-router';
import { loadBest } from '../lib/bestScore';

export default function GameMenu() {
  const router = useRouter();
  const [best, setBest] = useState(0);

  // Reload the best score every time this screen is shown (e.g. after a game).
  useFocusEffect(
    useCallback(() => {
      let active = true;
      loadBest().then((value) => {
        if (active) setBest(value);
      });
      return () => {
        active = false;
      };
    }, []),
  );

  return (
    <View style={styles.container}>
      <Text style={styles.title}>Catch</Text>
      <Text style={styles.best}>{`Best: ${best}`}</Text>
      <Pressable
        accessibilityRole="button"
        style={({ pressed }) => [styles.button, pressed && styles.buttonPressed]}
        onPress={() => router.push('/game')}
      >
        <Text style={styles.buttonText}>Play</Text>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#101828',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 24,
    padding: 24,
  },
  title: {
    color: '#f5c04a',
    fontSize: 64,
    fontWeight: '800',
  },
  best: {
    color: '#e4e7ec',
    fontSize: 22,
    fontWeight: '600',
  },
  button: {
    backgroundColor: '#f5c04a',
    paddingVertical: 14,
    paddingHorizontal: 48,
    borderRadius: 14,
    marginTop: 16,
  },
  buttonPressed: {
    opacity: 0.8,
  },
  buttonText: {
    color: '#101828',
    fontSize: 20,
    fontWeight: '700',
  },
});
