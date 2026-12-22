import { useState } from 'react';
import { Pressable, StyleSheet, Switch, Text, View } from 'react-native';
import { StatusBar } from 'expo-status-bar';

const INITIAL_NOTIFICATIONS = true;
const INITIAL_DARK_MODE = false;

const lightColors = {
  background: '#fff',
  text: '#000',
  muted: '#444',
  buttonBackground: '#e5e5ea',
};

const darkColors = {
  background: '#000',
  text: '#fff',
  muted: '#bbb',
  buttonBackground: '#2c2c2e',
};

export function Settings() {
  const [notifications, setNotifications] = useState(INITIAL_NOTIFICATIONS);
  const [darkMode, setDarkMode] = useState(INITIAL_DARK_MODE);

  const colors = darkMode ? darkColors : lightColors;

  const reset = () => {
    setNotifications(INITIAL_NOTIFICATIONS);
    setDarkMode(INITIAL_DARK_MODE);
  };

  return (
    <View style={[styles.container, { backgroundColor: colors.background }]}>
      <StatusBar style={darkMode ? 'light' : 'dark'} />

      <View style={styles.row}>
        <Text style={[styles.label, { color: colors.text }]}>Notifications</Text>
        <Switch
          value={notifications}
          onValueChange={setNotifications}
          accessibilityLabel="Notifications"
        />
      </View>

      <View style={styles.row}>
        <Text style={[styles.label, { color: colors.text }]}>Dark mode</Text>
        <Switch
          value={darkMode}
          onValueChange={setDarkMode}
          accessibilityLabel="Dark mode"
        />
      </View>

      <Text style={[styles.summary, { color: colors.muted }]}>
        {`Notifications ${notifications ? 'on' : 'off'}, dark mode ${darkMode ? 'on' : 'off'}`}
      </Text>

      <Pressable
        onPress={reset}
        accessibilityRole="button"
        style={({ pressed }) => [
          styles.button,
          { backgroundColor: colors.buttonBackground, opacity: pressed ? 0.7 : 1 },
        ]}
      >
        <Text style={[styles.buttonText, { color: colors.text }]}>Reset</Text>
      </Pressable>
    </View>
  );
}

export default Settings;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    paddingHorizontal: 24,
    paddingTop: 80,
    gap: 20,
  },
  row: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
  },
  label: {
    fontSize: 17,
  },
  summary: {
    fontSize: 15,
  },
  button: {
    alignSelf: 'flex-start',
    paddingVertical: 10,
    paddingHorizontal: 20,
    borderRadius: 8,
  },
  buttonText: {
    fontSize: 17,
    fontWeight: '600',
  },
});
