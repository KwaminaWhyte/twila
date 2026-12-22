import { useState } from 'react';
import {
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';

export const CITIES = ['Accra', 'Kumasi', 'Tamale', 'Cape Coast'] as const;
export type City = (typeof CITIES)[number];

type FieldErrors = {
  fullName?: string;
  phone?: string;
};

const PHONE_PATTERN = /^\d{10}$/;

export default function AddressForm() {
  const [fullName, setFullName] = useState('');
  const [phone, setPhone] = useState('');
  const [city, setCity] = useState<City>('Accra');
  const [errors, setErrors] = useState<FieldErrors>({});
  const [summary, setSummary] = useState<string | null>(null);

  function handleSave() {
    const trimmedName = fullName.trim();
    const nextErrors: FieldErrors = {};

    if (trimmedName === '') {
      nextErrors.fullName = 'Enter your full name';
    }
    if (!PHONE_PATTERN.test(phone)) {
      nextErrors.phone = 'Enter a 10-digit phone number';
    }

    if (nextErrors.fullName || nextErrors.phone) {
      setErrors(nextErrors);
      setSummary(null);
      return;
    }

    // Both fields are valid: replace any messages with the summary line.
    setErrors({});
    setSummary(`Deliver to ${trimmedName}, ${city}, ${phone}`);
  }

  return (
    <ScrollView
      style={styles.screen}
      contentContainerStyle={styles.content}
      keyboardShouldPersistTaps="handled"
    >
      <View style={styles.field}>
        <Text style={styles.label}>Full name</Text>
        <TextInput
          value={fullName}
          onChangeText={setFullName}
          style={[styles.input, errors.fullName ? styles.inputError : null]}
          autoCapitalize="words"
          autoCorrect={false}
          accessibilityLabel="Full name"
        />
        {errors.fullName ? (
          <Text style={styles.error}>{errors.fullName}</Text>
        ) : null}
      </View>

      <View style={styles.field}>
        <Text style={styles.label}>Phone</Text>
        <TextInput
          value={phone}
          onChangeText={setPhone}
          style={[styles.input, errors.phone ? styles.inputError : null]}
          keyboardType="phone-pad"
          accessibilityLabel="Phone"
        />
        {errors.phone ? <Text style={styles.error}>{errors.phone}</Text> : null}
      </View>

      <View style={styles.field}>
        <Text style={styles.label}>City</Text>
        <View style={styles.cityRow} accessibilityRole="radiogroup">
          {CITIES.map((option) => {
            const selected = option === city;
            return (
              <Pressable
                key={option}
                onPress={() => setCity(option)}
                accessibilityRole="radio"
                accessibilityState={{ selected }}
                style={[styles.cityOption, selected && styles.cityOptionSelected]}
              >
                <Text
                  style={[
                    styles.cityOptionText,
                    selected && styles.cityOptionTextSelected,
                  ]}
                >
                  {option}
                </Text>
              </Pressable>
            );
          })}
        </View>
      </View>

      <Pressable
        onPress={handleSave}
        accessibilityRole="button"
        style={({ pressed }) => [styles.button, pressed && styles.buttonPressed]}
      >
        <Text style={styles.buttonText}>Save address</Text>
      </Pressable>

      {summary ? (
        <Text style={styles.summary} accessibilityLiveRegion="polite">
          {summary}
        </Text>
      ) : null}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  screen: {
    flex: 1,
    backgroundColor: '#fff',
  },
  content: {
    padding: 20,
    gap: 16,
  },
  field: {
    gap: 6,
  },
  label: {
    fontSize: 14,
    fontWeight: '600',
    color: '#333',
  },
  input: {
    borderWidth: 1,
    borderColor: '#ccc',
    borderRadius: 8,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 16,
    color: '#111',
  },
  inputError: {
    borderColor: '#c62828',
  },
  error: {
    fontSize: 13,
    color: '#c62828',
  },
  cityRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
  },
  cityOption: {
    borderWidth: 1,
    borderColor: '#ccc',
    borderRadius: 20,
    paddingHorizontal: 14,
    paddingVertical: 8,
  },
  cityOptionSelected: {
    backgroundColor: '#1b5e20',
    borderColor: '#1b5e20',
  },
  cityOptionText: {
    fontSize: 15,
    color: '#333',
  },
  cityOptionTextSelected: {
    color: '#fff',
    fontWeight: '600',
  },
  button: {
    backgroundColor: '#1b5e20',
    borderRadius: 8,
    paddingVertical: 14,
    alignItems: 'center',
  },
  buttonPressed: {
    opacity: 0.8,
  },
  buttonText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
  summary: {
    fontSize: 15,
    color: '#1b5e20',
    fontWeight: '500',
  },
});
