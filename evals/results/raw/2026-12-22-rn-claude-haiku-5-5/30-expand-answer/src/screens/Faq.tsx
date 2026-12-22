import { useState } from 'react';
import { Animated, Easing, Pressable, StyleSheet, Text, View } from 'react-native';

const QUESTION = 'How do refunds work?';
const ANSWER = 'Refunds reach your account within 3 days.';
const ANIMATION_DURATION = 250;

export default function Faq() {
  const [open, setOpen] = useState(false);
  // Keeps the answer mounted while the hide animation runs.
  const [answerMounted, setAnswerMounted] = useState(false);
  // 0 = hidden, 1 = shown. Drives opacity and slide; native driver keeps it smooth.
  const [progress] = useState(() => new Animated.Value(0));

  const animateTo = (toValue: 0 | 1, onDone?: () => void) => {
    Animated.timing(progress, {
      toValue,
      duration: ANIMATION_DURATION,
      easing: toValue === 1 ? Easing.out(Easing.cubic) : Easing.in(Easing.cubic),
      useNativeDriver: true,
    }).start(({ finished }) => {
      if (finished) onDone?.();
    });
  };

  const toggleAnswer = () => {
    if (open) {
      setOpen(false);
      animateTo(0, () => setAnswerMounted(false));
    } else {
      setOpen(true);
      setAnswerMounted(true);
      animateTo(1);
    }
  };

  const answerStyle = {
    opacity: progress,
    transform: [
      {
        translateY: progress.interpolate({
          inputRange: [0, 1],
          outputRange: [-8, 0],
        }),
      },
    ],
  };

  return (
    <View style={styles.container}>
      <View style={styles.card}>
        <Text style={styles.question}>{QUESTION}</Text>

        {answerMounted ? (
          <Animated.View style={[styles.answerWrapper, answerStyle]}>
            <Text style={styles.answer}>{ANSWER}</Text>
          </Animated.View>
        ) : null}

        <Pressable
          onPress={toggleAnswer}
          accessibilityRole="button"
          accessibilityState={{ expanded: open }}
          style={({ pressed }) => [styles.button, pressed && styles.buttonPressed]}
        >
          <Text style={styles.buttonText}>{open ? 'Hide answer' : 'Show answer'}</Text>
        </Pressable>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    justifyContent: 'center',
    padding: 24,
  },
  card: {
    gap: 16,
  },
  question: {
    fontSize: 20,
    fontWeight: '600',
    color: '#111',
  },
  answerWrapper: {
    paddingVertical: 4,
  },
  answer: {
    fontSize: 16,
    lineHeight: 22,
    color: '#444',
  },
  button: {
    alignSelf: 'flex-start',
    backgroundColor: '#111',
    paddingVertical: 10,
    paddingHorizontal: 18,
    borderRadius: 8,
  },
  buttonPressed: {
    opacity: 0.7,
  },
  buttonText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '500',
  },
});
