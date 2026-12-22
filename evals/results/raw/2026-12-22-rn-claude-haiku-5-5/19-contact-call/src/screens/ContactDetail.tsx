import { useLocalSearchParams } from 'expo-router';
import { Stack } from 'expo-router/stack';
import { Linking, Pressable, StyleSheet, Text, View } from 'react-native';

import { findContact } from '../data/contacts';

export function ContactDetail() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const contact = findContact(id);

  if (!contact) {
    return (
      <View style={styles.container}>
        <Text style={styles.name}>Contact not found</Text>
      </View>
    );
  }

  const openUrl = (url: string) => {
    Linking.openURL(url).catch((error) => {
      console.warn('Could not open URL', url, error);
    });
  };

  return (
    <View style={styles.container}>
      <Stack.Screen options={{ title: contact.name }} />
      <Text style={styles.name}>{contact.name}</Text>
      <Text style={styles.number}>{contact.number}</Text>

      <Pressable
        accessibilityRole="button"
        style={({ pressed }) => [styles.button, pressed && styles.buttonPressed]}
        onPress={() => openUrl(`tel:${contact.number}`)}>
        <Text style={styles.buttonText}>Call</Text>
      </Pressable>

      <Pressable
        accessibilityRole="button"
        style={({ pressed }) => [styles.button, pressed && styles.buttonPressed]}
        onPress={() => openUrl(`sms:${contact.number}`)}>
        <Text style={styles.buttonText}>Send a text</Text>
      </Pressable>
    </View>
  );
}

export default ContactDetail;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
    gap: 12,
  },
  name: {
    fontSize: 24,
    fontWeight: '600',
    color: '#000',
  },
  number: {
    fontSize: 18,
    color: '#555',
    marginBottom: 24,
  },
  button: {
    width: '80%',
    paddingVertical: 14,
    borderRadius: 10,
    backgroundColor: '#007AFF',
    alignItems: 'center',
  },
  buttonPressed: {
    opacity: 0.7,
  },
  buttonText: {
    fontSize: 17,
    fontWeight: '600',
    color: '#fff',
  },
});
