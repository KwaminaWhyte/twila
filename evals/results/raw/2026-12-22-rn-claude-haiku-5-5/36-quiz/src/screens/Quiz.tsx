import { useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

type Question = {
  prompt: string;
  options: string[];
  answer: string;
};

const QUESTIONS: Question[] = [
  {
    prompt: 'What is the capital of Ghana?',
    options: ['Kumasi', 'Accra', 'Tamale'],
    answer: 'Accra',
  },
  {
    prompt: 'How many days are in a week?',
    options: ['5', '7', '10'],
    answer: '7',
  },
  {
    prompt: 'Which is a primary colour?',
    options: ['Green', 'Red', 'Purple'],
    answer: 'Red',
  },
];

export function Quiz() {
  const [index, setIndex] = useState(0);
  const [selected, setSelected] = useState<string | null>(null);
  const [score, setScore] = useState(0);
  const [finished, setFinished] = useState(false);

  const question = QUESTIONS[index];
  const isLast = index === QUESTIONS.length - 1;
  const answered = selected !== null;

  function handleSelect(option: string) {
    if (answered) return;
    setSelected(option);
    if (option === question.answer) {
      setScore((s) => s + 1);
    }
  }

  function handleNext() {
    if (isLast) {
      setFinished(true);
    } else {
      setIndex((i) => i + 1);
      setSelected(null);
    }
  }

  function handlePlayAgain() {
    setIndex(0);
    setSelected(null);
    setScore(0);
    setFinished(false);
  }

  if (finished) {
    return (
      <View style={[styles.container, styles.finishedContainer]}>
        <Text style={styles.score}>{`You got ${score} of ${QUESTIONS.length}`}</Text>
        <Pressable
          accessibilityRole="button"
          onPress={handlePlayAgain}
          style={({ pressed }) => [styles.button, pressed && styles.buttonPressed]}
        >
          <Text style={styles.buttonText}>Play again</Text>
        </Pressable>
      </View>
    );
  }

  let feedback: string | null = null;
  if (answered) {
    feedback =
      selected === question.answer
        ? 'Correct!'
        : `Not quite: the answer is ${question.answer}`;
  }

  return (
    <View style={styles.container}>
      <Text style={styles.progress}>{`Question ${index + 1} of ${QUESTIONS.length}`}</Text>
      <Text style={styles.prompt}>{question.prompt}</Text>

      <View style={styles.options}>
        {question.options.map((option) => {
          const isSelected = selected === option;
          const isCorrect = option === question.answer;
          return (
            <Pressable
              key={option}
              accessibilityRole="button"
              accessibilityState={{ disabled: answered, selected: isSelected }}
              disabled={answered}
              onPress={() => handleSelect(option)}
              style={({ pressed }) => [
                styles.button,
                answered && isCorrect && styles.buttonCorrect,
                answered && isSelected && !isCorrect && styles.buttonWrong,
                !answered && pressed && styles.buttonPressed,
                answered && !isSelected && !isCorrect && styles.buttonDimmed,
              ]}
            >
              <Text style={styles.buttonText}>{option}</Text>
            </Pressable>
          );
        })}
      </View>

      {feedback !== null && (
        <Text
          accessibilityLiveRegion="polite"
          style={[styles.feedback, selected === question.answer ? styles.feedbackCorrect : styles.feedbackWrong]}
        >
          {feedback}
        </Text>
      )}

      {answered && (
        <Pressable
          accessibilityRole="button"
          onPress={handleNext}
          style={({ pressed }) => [styles.nextButton, pressed && styles.buttonPressed]}
        >
          <Text style={styles.buttonText}>{isLast ? 'See score' : 'Next question'}</Text>
        </Pressable>
      )}
    </View>
  );
}

export default Quiz;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    paddingHorizontal: 24,
    paddingTop: 80,
    paddingBottom: 40,
    gap: 16,
  },
  progress: {
    fontSize: 14,
    color: '#666',
  },
  prompt: {
    fontSize: 24,
    fontWeight: '600',
    color: '#111',
    marginBottom: 8,
  },
  options: {
    gap: 12,
  },
  button: {
    paddingVertical: 14,
    paddingHorizontal: 20,
    borderRadius: 10,
    borderWidth: 1,
    borderColor: '#ccc',
    backgroundColor: '#f5f5f5',
    alignItems: 'center',
  },
  nextButton: {
    marginTop: 8,
    paddingVertical: 14,
    paddingHorizontal: 20,
    borderRadius: 10,
    backgroundColor: '#1f6feb',
    alignItems: 'center',
  },
  buttonPressed: {
    opacity: 0.7,
  },
  buttonCorrect: {
    borderColor: '#2e7d32',
    backgroundColor: '#e8f5e9',
  },
  buttonWrong: {
    borderColor: '#c62828',
    backgroundColor: '#ffebee',
  },
  buttonDimmed: {
    opacity: 0.5,
  },
  buttonText: {
    fontSize: 17,
    fontWeight: '500',
    color: '#111',
  },
  feedback: {
    fontSize: 18,
    fontWeight: '600',
    marginTop: 8,
  },
  feedbackCorrect: {
    color: '#2e7d32',
  },
  feedbackWrong: {
    color: '#c62828',
  },
  score: {
    fontSize: 28,
    fontWeight: '700',
    color: '#111',
    textAlign: 'center',
  },
  finishedContainer: {
    justifyContent: 'center',
  },
});
