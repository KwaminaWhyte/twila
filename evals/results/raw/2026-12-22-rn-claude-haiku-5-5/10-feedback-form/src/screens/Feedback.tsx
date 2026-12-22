import { useState } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';

const FEEDBACK_URL = 'https://api.example.com/feedback';
const RATINGS = [1, 2, 3, 4, 5] as const;
type Rating = (typeof RATINGS)[number];

export default function Feedback() {
  const [rating, setRating] = useState<Rating | null>(null);
  const [comment, setComment] = useState('');
  const [sending, setSending] = useState(false);
  const [submitted, setSubmitted] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleSend() {
    if (rating === null || sending) return;

    setSending(true);
    setError(null);
    try {
      const response = await fetch(FEEDBACK_URL, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ rating, comment }),
      });
      if (!response.ok) {
        throw new Error(`Request failed with status ${response.status}`);
      }
      setSubmitted(true);
    } catch {
      setError("Couldn't send. Try again.");
    } finally {
      setSending(false);
    }
  }

  if (submitted) {
    return (
      <View style={styles.container}>
        <Text style={styles.thanks}>Thanks for your feedback!</Text>
      </View>
    );
  }

  const canSend = rating !== null && !sending;

  return (
    <ScrollView
      contentContainerStyle={styles.container}
      keyboardShouldPersistTaps="handled"
    >
      <View style={styles.ratingRow}>
        {RATINGS.map((value) => {
          const selected = rating === value;
          return (
            <Pressable
              key={value}
              accessibilityRole="button"
              accessibilityLabel={String(value)}
              accessibilityState={{ selected }}
              onPress={() => setRating(value)}
              style={[styles.ratingButton, selected && styles.ratingButtonSelected]}
            >
              <Text style={[styles.ratingText, selected && styles.ratingTextSelected]}>
                {value}
              </Text>
            </Pressable>
          );
        })}
      </View>

      {rating !== null && (
        <Text style={styles.ratingLabel}>{`Your rating: ${rating}`}</Text>
      )}

      <TextInput
        style={styles.input}
        placeholder="Tell us more"
        multiline
        textAlignVertical="top"
        value={comment}
        onChangeText={setComment}
        editable={!sending}
      />

      {error !== null && <Text style={styles.error}>{error}</Text>}

      <Pressable
        accessibilityRole="button"
        accessibilityState={{ disabled: !canSend }}
        disabled={!canSend}
        onPress={handleSend}
        style={[styles.sendButton, !canSend && styles.sendButtonDisabled]}
      >
        <Text style={styles.sendText}>Send</Text>
      </Pressable>
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: {
    flexGrow: 1,
    padding: 24,
    paddingTop: 64,
    gap: 16,
    backgroundColor: '#fff',
    justifyContent: 'center',
  },
  ratingRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
  },
  ratingButton: {
    width: 52,
    height: 52,
    borderRadius: 26,
    borderWidth: 1,
    borderColor: '#999',
    alignItems: 'center',
    justifyContent: 'center',
  },
  ratingButtonSelected: {
    backgroundColor: '#1d4ed8',
    borderColor: '#1d4ed8',
  },
  ratingText: {
    fontSize: 18,
    color: '#111',
  },
  ratingTextSelected: {
    color: '#fff',
    fontWeight: '600',
  },
  ratingLabel: {
    fontSize: 16,
    textAlign: 'center',
  },
  input: {
    minHeight: 120,
    borderWidth: 1,
    borderColor: '#999',
    borderRadius: 8,
    padding: 12,
    fontSize: 16,
  },
  error: {
    color: '#b91c1c',
    textAlign: 'center',
  },
  sendButton: {
    backgroundColor: '#1d4ed8',
    borderRadius: 8,
    paddingVertical: 14,
    alignItems: 'center',
  },
  sendButtonDisabled: {
    backgroundColor: '#9ca3af',
  },
  sendText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
  thanks: {
    fontSize: 20,
    fontWeight: '600',
    textAlign: 'center',
  },
});
