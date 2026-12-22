import { useEffect, useRef, useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { useLocalSearchParams, useRouter } from 'expo-router';
import { loadBest, saveBest } from '../lib/bestScore';

export default function GameOver() {
  const router = useRouter();
  const params = useLocalSearchParams<{ score?: string }>();
  const score = Number(params.score) || 0;

  const [isNewBest, setIsNewBest] = useState(false);
  const checked = useRef(false);

  // Compare with the saved best once, and save the new one if it was beaten.
  useEffect(() => {
    if (checked.current) return;
    checked.current = true;
    (async () => {
      const best = await loadBest();
      if (score > best) {
        await saveBest(score);
        setIsNewBest(true);
      }
    })();
  }, [score]);

  return (
    <View style={styles.container}>
      <Text style={styles.score}>{`Score: ${score}`}</Text>
      {isNewBest && <Text style={styles.newBest}>New best!</Text>}
      <View style={styles.buttons}>
        <Pressable
          accessibilityRole="button"
          style={({ pressed }) => [styles.button, pressed && styles.buttonPressed]}
          onPress={() => router.replace('/game')}
        >
          <Text style={styles.buttonText}>Play again</Text>
        </Pressable>
        <Pressable
          accessibilityRole="button"
          style={({ pressed }) => [styles.button, styles.secondary, pressed && styles.buttonPressed]}
          onPress={() => router.navigate('/')}
        >
          <Text style={[styles.buttonText, styles.secondaryText]}>Menu</Text>
        </Pressable>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#101828',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 16,
    padding: 24,
  },
  score: {
    color: '#e4e7ec',
    fontSize: 48,
    fontWeight: '800',
  },
  newBest: {
    color: '#f5c04a',
    fontSize: 28,
    fontWeight: '700',
  },
  buttons: {
    gap: 14,
    marginTop: 32,
    width: '100%',
    maxWidth: 320,
  },
  button: {
    backgroundColor: '#f5c04a',
    paddingVertical: 14,
    borderRadius: 14,
    alignItems: 'center',
  },
  secondary: {
    backgroundColor: 'transparent',
    borderWidth: 2,
    borderColor: '#f5c04a',
  },
  buttonPressed: {
    opacity: 0.8,
  },
  buttonText: {
    color: '#101828',
    fontSize: 20,
    fontWeight: '700',
  },
  secondaryText: {
    color: '#f5c04a',
  },
});
