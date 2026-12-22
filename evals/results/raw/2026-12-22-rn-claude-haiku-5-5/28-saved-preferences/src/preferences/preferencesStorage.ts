import AsyncStorage from '@react-native-async-storage/async-storage';

export type Units = 'metric' | 'imperial';

export type Preferences = {
  units: Units;
  soundOn: boolean;
};

export const DEFAULT_PREFERENCES: Preferences = {
  units: 'metric',
  soundOn: true,
};

const STORAGE_KEY = 'savedpreferences.preferences';

function isUnits(value: unknown): value is Units {
  return value === 'metric' || value === 'imperial';
}

/** Reads saved preferences from the device. Falls back to defaults for anything missing or invalid. */
export async function loadPreferences(): Promise<Preferences> {
  try {
    const raw = await AsyncStorage.getItem(STORAGE_KEY);
    if (!raw) {
      return DEFAULT_PREFERENCES;
    }
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== 'object' || parsed === null) {
      return DEFAULT_PREFERENCES;
    }
    const data = parsed as Record<string, unknown>;
    return {
      units: isUnits(data.units) ? data.units : DEFAULT_PREFERENCES.units,
      soundOn: typeof data.soundOn === 'boolean' ? data.soundOn : DEFAULT_PREFERENCES.soundOn,
    };
  } catch {
    return DEFAULT_PREFERENCES;
  }
}

/** Saves preferences to the device so they survive an app restart. */
export async function savePreferences(preferences: Preferences): Promise<void> {
  try {
    await AsyncStorage.setItem(STORAGE_KEY, JSON.stringify(preferences));
  } catch {
    // Saving is best-effort; the in-memory value still applies for this session.
  }
}
