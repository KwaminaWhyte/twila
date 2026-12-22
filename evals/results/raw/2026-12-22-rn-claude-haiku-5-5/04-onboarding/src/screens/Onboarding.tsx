import { useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import { router } from 'expo-router';

const PAGES = ['Track your spending', 'Set a budget', 'Save for goals'];

export default function Onboarding() {
  const [index, setIndex] = useState(0);
  const isLast = index === PAGES.length - 1;

  const goHome = () => router.replace('/home');

  const handleNext = () => {
    if (isLast) {
      goHome();
    } else {
      setIndex((i) => i + 1);
    }
  };

  return (
    <SafeAreaView style={styles.safe}>
      <View style={styles.container}>
        <View style={styles.topRow}>
          {!isLast ? (
            <Pressable
              onPress={goHome}
              accessibilityRole="button"
              hitSlop={12}
              style={({ pressed }) => [pressed && styles.pressed]}
            >
              <Text style={styles.skip}>Skip</Text>
            </Pressable>
          ) : (
            <View />
          )}
        </View>

        <View style={styles.content}>
          <Text style={styles.progress}>{`${index + 1} of ${PAGES.length}`}</Text>
          <Text style={styles.title}>{PAGES[index]}</Text>
        </View>

        <Pressable
          onPress={handleNext}
          accessibilityRole="button"
          style={({ pressed }) => [styles.primary, pressed && styles.pressed]}
        >
          <Text style={styles.primaryText}>{isLast ? 'Get started' : 'Next'}</Text>
        </Pressable>
      </View>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  safe: {
    flex: 1,
    backgroundColor: '#fff',
  },
  container: {
    flex: 1,
    paddingHorizontal: 24,
    paddingBottom: 24,
  },
  topRow: {
    height: 44,
    justifyContent: 'center',
    alignItems: 'flex-end',
  },
  skip: {
    fontSize: 17,
    color: '#555',
  },
  content: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  progress: {
    fontSize: 14,
    color: '#777',
    marginBottom: 12,
  },
  title: {
    fontSize: 32,
    fontWeight: '700',
    color: '#111',
    textAlign: 'center',
  },
  primary: {
    backgroundColor: '#2563eb',
    borderRadius: 12,
    paddingVertical: 16,
    alignItems: 'center',
  },
  primaryText: {
    color: '#fff',
    fontSize: 17,
    fontWeight: '600',
  },
  pressed: {
    opacity: 0.7,
  },
});
