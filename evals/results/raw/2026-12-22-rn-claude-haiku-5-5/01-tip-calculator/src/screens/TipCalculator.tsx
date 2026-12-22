import { useState } from 'react';
import { Pressable, StyleSheet, Text, TextInput, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

const TIP_OPTIONS = [0.1, 0.15, 0.2] as const;
type TipRate = (typeof TIP_OPTIONS)[number];

/** Returns the bill as a number, or null when the input is empty or not a valid amount. */
function parseBill(text: string): number | null {
  const trimmed = text.trim();
  if (trimmed === '') return null;
  const value = Number(trimmed);
  if (!Number.isFinite(value) || value < 0) return null;
  return value;
}

/** Formats a value in cents as "12.34" (always two decimals). */
function formatCents(cents: number): string {
  return (cents / 100).toFixed(2);
}

export function TipCalculator() {
  const [billText, setBillText] = useState('');
  const [tipRate, setTipRate] = useState<TipRate>(0.15);

  const bill = parseBill(billText);

  // Work in whole cents to avoid floating-point drift in the displayed values.
  const billCents = bill === null ? 0 : Math.round(bill * 100);
  const tipCents = Math.round(billCents * tipRate);
  const totalCents = billCents + tipCents;

  return (
    <SafeAreaView style={styles.container}>
      <View style={styles.content}>
        <TextInput
          style={styles.input}
          placeholder="Bill amount"
          keyboardType="decimal-pad"
          value={billText}
          onChangeText={setBillText}
        />

        <View style={styles.tipRow}>
          {TIP_OPTIONS.map((rate) => {
            const selected = rate === tipRate;
            const label = `${Math.round(rate * 100)}%`;
            return (
              <Pressable
                key={label}
                accessibilityRole="button"
                accessibilityState={{ selected }}
                onPress={() => setTipRate(rate)}
                style={[styles.tipButton, selected && styles.tipButtonSelected]}
              >
                <Text
                  style={[styles.tipButtonText, selected && styles.tipButtonTextSelected]}
                >
                  {label}
                </Text>
              </Pressable>
            );
          })}
        </View>

        {bill === null ? (
          <Text style={styles.message}>Enter the bill amount</Text>
        ) : (
          <View style={styles.results}>
            <Text style={styles.resultText}>{`Tip: ${formatCents(tipCents)}`}</Text>
            <Text style={styles.resultText}>{`Total: ${formatCents(totalCents)}`}</Text>
          </View>
        )}
      </View>
    </SafeAreaView>
  );
}

export default TipCalculator;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
  },
  content: {
    flex: 1,
    padding: 24,
    gap: 24,
  },
  input: {
    borderWidth: 1,
    borderColor: '#ccc',
    borderRadius: 8,
    paddingHorizontal: 16,
    paddingVertical: 12,
    fontSize: 18,
  },
  tipRow: {
    flexDirection: 'row',
    gap: 12,
  },
  tipButton: {
    flex: 1,
    alignItems: 'center',
    paddingVertical: 12,
    borderRadius: 8,
    borderWidth: 1,
    borderColor: '#007AFF',
    backgroundColor: '#fff',
  },
  tipButtonSelected: {
    backgroundColor: '#007AFF',
  },
  tipButtonText: {
    fontSize: 16,
    fontWeight: '600',
    color: '#007AFF',
  },
  tipButtonTextSelected: {
    color: '#fff',
  },
  message: {
    fontSize: 16,
    color: '#666',
    textAlign: 'center',
  },
  results: {
    gap: 8,
  },
  resultText: {
    fontSize: 24,
    fontWeight: '700',
  },
});
