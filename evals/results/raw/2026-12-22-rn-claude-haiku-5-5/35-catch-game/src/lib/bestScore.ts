import AsyncStorage from '@react-native-async-storage/async-storage';

const BEST_KEY = 'catch.bestScore';

/** Returns the best score saved on this phone, or 0 if none yet. */
export async function loadBest(): Promise<number> {
  const raw = await AsyncStorage.getItem(BEST_KEY);
  const value = raw == null ? 0 : parseInt(raw, 10);
  return Number.isFinite(value) && value > 0 ? value : 0;
}

/** Saves a new best score on this phone. */
export async function saveBest(score: number): Promise<void> {
  await AsyncStorage.setItem(BEST_KEY, String(score));
}
