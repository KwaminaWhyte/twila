import { useEffect, useState } from 'react';
import { StyleSheet, Switch, Text, View } from 'react-native';
import { Picker } from '@react-native-picker/picker';

import {
  DEFAULT_PREFERENCES,
  loadPreferences,
  savePreferences,
  type Preferences as PreferencesValue,
  type Units,
} from '../preferences/preferencesStorage';

export function Preferences() {
  const [preferences, setPreferences] = useState<PreferencesValue>(DEFAULT_PREFERENCES);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    let active = true;
    loadPreferences().then((saved) => {
      if (active) {
        setPreferences(saved);
        setLoaded(true);
      }
    });
    return () => {
      active = false;
    };
  }, []);

  const updatePreferences = (next: PreferencesValue) => {
    setPreferences(next);
    void savePreferences(next);
  };

  const handleUnitsChange = (units: Units) => {
    updatePreferences({ ...preferences, units });
  };

  const handleSoundChange = (soundOn: boolean) => {
    updatePreferences({ ...preferences, soundOn });
  };

  // Wait for saved values so the screen never flashes the defaults before showing the real choices.
  if (!loaded) {
    return null;
  }

  return (
    <View style={styles.container}>
      <Text style={styles.title}>Preferences</Text>

      <View style={styles.row}>
        <Text style={styles.label}>Units</Text>
        <Picker
          selectedValue={preferences.units}
          onValueChange={(value) => handleUnitsChange(value as Units)}
          style={styles.picker}
          accessibilityLabel="Units"
        >
          <Picker.Item label="Metric" value="metric" />
          <Picker.Item label="Imperial" value="imperial" />
        </Picker>
      </View>

      <Text style={styles.summary}>
        {preferences.units === 'metric' ? 'Distances in km' : 'Distances in miles'}
      </Text>

      <View style={styles.row}>
        <Text style={styles.label}>Sound</Text>
        <Switch
          value={preferences.soundOn}
          onValueChange={handleSoundChange}
          accessibilityLabel="Sound"
        />
      </View>

      <Text style={styles.summary}>
        {preferences.soundOn ? 'Sound is on' : 'Sound is off'}
      </Text>
    </View>
  );
}

export default Preferences;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    paddingHorizontal: 20,
    paddingTop: 60,
    gap: 12,
  },
  title: {
    fontSize: 28,
    fontWeight: '700',
    marginBottom: 8,
  },
  row: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    minHeight: 48,
  },
  label: {
    fontSize: 17,
    fontWeight: '600',
  },
  picker: {
    width: 180,
  },
  summary: {
    fontSize: 15,
    color: '#555',
    marginBottom: 8,
  },
});
