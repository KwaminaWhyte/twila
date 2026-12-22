import { useState } from 'react';
import { Pressable, StyleSheet, Text, TextInput, View } from 'react-native';

type Step = 1 | 2 | 3;

const DAYS = ['Mon', 'Tue', 'Wed'] as const;
type Day = (typeof DAYS)[number];

export function Booking() {
  const [step, setStep] = useState<Step>(1);
  const [name, setName] = useState('');
  const [day, setDay] = useState<Day | null>(null);
  const [booked, setBooked] = useState(false);

  const canProceed = step === 1 ? name.trim().length > 0 : step === 2 ? day !== null : true;

  const goNext = () => {
    if (!canProceed) return;
    if (step < 3) setStep((step + 1) as Step);
  };

  const goBack = () => {
    if (step > 1) setStep((step - 1) as Step);
  };

  const confirm = () => {
    if (booked) return;
    setBooked(true);
  };

  return (
    <View style={styles.container}>
      <Text style={styles.stepLabel}>{`Step ${step} of 3`}</Text>

      {step === 1 && (
        <View style={styles.section}>
          <Text style={styles.label}>Your name</Text>
          <TextInput
            accessibilityLabel="Your name"
            placeholder="Your name"
            value={name}
            onChangeText={setName}
            style={styles.input}
            autoCapitalize="words"
            returnKeyType="next"
            onSubmitEditing={goNext}
          />
        </View>
      )}

      {step === 2 && (
        <View style={styles.section}>
          <Text style={styles.label}>Pick a day</Text>
          <View style={styles.dayRow}>
            {DAYS.map((d) => {
              const selected = day === d;
              return (
                <Pressable
                  key={d}
                  accessibilityRole="button"
                  accessibilityLabel={d}
                  accessibilityState={{ selected }}
                  onPress={() => setDay(d)}
                  style={({ pressed }) => [
                    styles.dayButton,
                    selected && styles.dayButtonSelected,
                    pressed && styles.pressed,
                  ]}
                >
                  <Text style={[styles.dayText, selected && styles.dayTextSelected]}>{d}</Text>
                </Pressable>
              );
            })}
          </View>
        </View>
      )}

      {step === 3 && (
        <View style={styles.section}>
          <Text style={styles.summary}>{`${name.trim()} on ${day}`}</Text>
        </View>
      )}

      <View style={styles.footer}>
        {step > 1 && (
          <Pressable
            accessibilityRole="button"
            onPress={goBack}
            style={({ pressed }) => [styles.button, styles.secondaryButton, pressed && styles.pressed]}
          >
            <Text style={styles.secondaryText}>Back</Text>
          </Pressable>
        )}

        {step < 3 ? (
          <Pressable
            accessibilityRole="button"
            accessibilityState={{ disabled: !canProceed }}
            disabled={!canProceed}
            onPress={goNext}
            style={({ pressed }) => [
              styles.button,
              styles.primaryButton,
              !canProceed && styles.disabledButton,
              pressed && canProceed && styles.pressed,
            ]}
          >
            <Text style={styles.primaryText}>Next</Text>
          </Pressable>
        ) : (
          <Pressable
            accessibilityRole="button"
            accessibilityState={{ disabled: booked }}
            disabled={booked}
            onPress={confirm}
            style={({ pressed }) => [
              styles.button,
              styles.primaryButton,
              booked && styles.disabledButton,
              pressed && !booked && styles.pressed,
            ]}
          >
            <Text style={styles.primaryText}>{booked ? 'Booked!' : 'Confirm'}</Text>
          </Pressable>
        )}
      </View>
    </View>
  );
}

export default Booking;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    paddingHorizontal: 24,
    paddingTop: 80,
    paddingBottom: 40,
  },
  stepLabel: {
    fontSize: 14,
    color: '#666',
    marginBottom: 24,
  },
  section: {
    flex: 1,
  },
  label: {
    fontSize: 18,
    fontWeight: '600',
    marginBottom: 12,
  },
  input: {
    borderWidth: 1,
    borderColor: '#ccc',
    borderRadius: 8,
    paddingHorizontal: 14,
    paddingVertical: 12,
    fontSize: 16,
  },
  dayRow: {
    flexDirection: 'row',
    gap: 12,
  },
  dayButton: {
    flex: 1,
    borderWidth: 1,
    borderColor: '#ccc',
    borderRadius: 8,
    paddingVertical: 14,
    alignItems: 'center',
  },
  dayButtonSelected: {
    backgroundColor: '#1d4ed8',
    borderColor: '#1d4ed8',
  },
  dayText: {
    fontSize: 16,
    color: '#111',
  },
  dayTextSelected: {
    color: '#fff',
    fontWeight: '600',
  },
  summary: {
    fontSize: 24,
    fontWeight: '600',
  },
  footer: {
    flexDirection: 'row',
    gap: 12,
    justifyContent: 'flex-end',
  },
  button: {
    minWidth: 96,
    borderRadius: 8,
    paddingVertical: 12,
    paddingHorizontal: 20,
    alignItems: 'center',
  },
  primaryButton: {
    backgroundColor: '#1d4ed8',
  },
  secondaryButton: {
    borderWidth: 1,
    borderColor: '#1d4ed8',
  },
  disabledButton: {
    backgroundColor: '#9ca3af',
    borderColor: '#9ca3af',
  },
  primaryText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
  secondaryText: {
    color: '#1d4ed8',
    fontSize: 16,
    fontWeight: '600',
  },
  pressed: {
    opacity: 0.7,
  },
});
