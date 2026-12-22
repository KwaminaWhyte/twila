import { useState } from 'react';
import { Button, StyleSheet, Text, TextInput, View } from 'react-native';

import { savePin } from '../utils/pinStorage';

const PIN_PATTERN = /^\d{4}$/;

export function CreatePin() {
  const [newPin, setNewPin] = useState('');
  const [confirmPin, setConfirmPin] = useState('');
  const [message, setMessage] = useState('');

  const handleSetPin = async () => {
    if (!PIN_PATTERN.test(newPin)) {
      setMessage('PIN must be 4 digits');
      return;
    }
    if (newPin !== confirmPin) {
      setMessage("PINs don't match");
      return;
    }

    try {
      await savePin(newPin);
      setMessage('PIN set');
    } catch {
      setMessage('Could not save PIN');
    }
  };

  return (
    <View style={styles.container}>
      <Text style={styles.label}>New PIN</Text>
      <TextInput
        style={styles.input}
        value={newPin}
        onChangeText={setNewPin}
        keyboardType="number-pad"
        secureTextEntry
        autoCapitalize="none"
        autoCorrect={false}
        accessibilityLabel="New PIN"
      />

      <Text style={styles.label}>Confirm PIN</Text>
      <TextInput
        style={styles.input}
        value={confirmPin}
        onChangeText={setConfirmPin}
        keyboardType="number-pad"
        secureTextEntry
        autoCapitalize="none"
        autoCorrect={false}
        accessibilityLabel="Confirm PIN"
      />

      <Button title="Set PIN" onPress={handleSetPin} />

      {message ? <Text style={styles.message}>{message}</Text> : null}
    </View>
  );
}

export default CreatePin;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    justifyContent: 'center',
    padding: 24,
    backgroundColor: '#fff',
  },
  label: {
    fontSize: 16,
    marginBottom: 6,
  },
  input: {
    borderWidth: 1,
    borderColor: '#999',
    borderRadius: 8,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 18,
    marginBottom: 16,
  },
  message: {
    marginTop: 16,
    textAlign: 'center',
    fontSize: 16,
  },
});
