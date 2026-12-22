import { useEffect, useState } from 'react';
import { Animated, Easing, Pressable, StyleSheet, Text, View } from 'react-native';
import Svg, { Circle } from 'react-native-svg';

const GOAL = 10000;
const START = 3000;
const INCREMENT = 1000;

const SIZE = 240;
const STROKE_WIDTH = 18;
const RADIUS = (SIZE - STROKE_WIDTH) / 2;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

const AnimatedCircle = Animated.createAnimatedComponent(Circle);

/** Formats a whole number with thousands separators, e.g. 10000 -> "10,000". */
function formatNumber(value: number): string {
  return value.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ',');
}

export default function Steps() {
  const [steps, setSteps] = useState(START);
  // Animated fraction of the goal (0 to 1) that drives the ring.
  const [progress] = useState(() => new Animated.Value(0));

  const reached = steps >= GOAL;

  useEffect(() => {
    const animation = Animated.timing(progress, {
      toValue: steps / GOAL,
      duration: 600,
      easing: Easing.out(Easing.cubic),
      // strokeDashoffset is not supported by the native driver.
      useNativeDriver: false,
    });
    animation.start();
    return () => animation.stop();
  }, [steps, progress]);

  const strokeDashoffset = progress.interpolate({
    inputRange: [0, 1],
    outputRange: [CIRCUMFERENCE, 0],
    extrapolate: 'clamp',
  });

  function addSteps() {
    setSteps((current) => Math.min(current + INCREMENT, GOAL));
  }

  return (
    <View style={styles.container}>
      <View style={styles.ringWrapper}>
        <Svg width={SIZE} height={SIZE} style={styles.ring}>
          <Circle
            cx={SIZE / 2}
            cy={SIZE / 2}
            r={RADIUS}
            stroke="#E5E7EB"
            strokeWidth={STROKE_WIDTH}
            fill="none"
          />
          <AnimatedCircle
            cx={SIZE / 2}
            cy={SIZE / 2}
            r={RADIUS}
            stroke="#22C55E"
            strokeWidth={STROKE_WIDTH}
            strokeLinecap="round"
            fill="none"
            strokeDasharray={`${CIRCUMFERENCE} ${CIRCUMFERENCE}`}
            strokeDashoffset={strokeDashoffset}
          />
        </Svg>
        <View style={styles.center} pointerEvents="none">
          <Text style={styles.label}>
            {`${formatNumber(steps)} of ${formatNumber(GOAL)} steps`}
          </Text>
        </View>
      </View>

      <Text style={styles.message} accessibilityLiveRegion="polite">
        {reached ? 'Goal reached!' : ' '}
      </Text>

      <Pressable
        accessibilityRole="button"
        accessibilityState={{ disabled: reached }}
        disabled={reached}
        onPress={addSteps}
        style={({ pressed }) => [
          styles.button,
          reached && styles.buttonDisabled,
          pressed && !reached && styles.buttonPressed,
        ]}
      >
        <Text style={styles.buttonText}>Add 1,000 steps</Text>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
  },
  ringWrapper: {
    width: SIZE,
    height: SIZE,
    alignItems: 'center',
    justifyContent: 'center',
  },
  ring: {
    // Start the stroke at the top of the circle instead of the right side.
    transform: [{ rotate: '-90deg' }],
  },
  center: {
    position: 'absolute',
    top: 0,
    right: 0,
    bottom: 0,
    left: 0,
    alignItems: 'center',
    justifyContent: 'center',
    paddingHorizontal: STROKE_WIDTH + 16,
  },
  label: {
    fontSize: 22,
    fontWeight: '600',
    color: '#111827',
    textAlign: 'center',
  },
  message: {
    marginTop: 24,
    height: 28,
    fontSize: 20,
    fontWeight: '700',
    color: '#16A34A',
  },
  button: {
    marginTop: 16,
    backgroundColor: '#2563EB',
    paddingVertical: 14,
    paddingHorizontal: 28,
    borderRadius: 12,
  },
  buttonPressed: {
    opacity: 0.8,
  },
  buttonDisabled: {
    backgroundColor: '#9CA3AF',
  },
  buttonText: {
    color: '#fff',
    fontSize: 17,
    fontWeight: '600',
  },
});
