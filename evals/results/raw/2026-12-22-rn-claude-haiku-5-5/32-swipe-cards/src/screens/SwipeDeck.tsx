import { useState } from 'react';
import {
  Animated,
  PanResponder,
  StyleSheet,
  Text,
  useWindowDimensions,
  View,
} from 'react-native';

type Product = {
  id: string;
  name: string;
};

type SwipeAction = 'like' | 'skip';

const PRODUCTS: Product[] = [
  { id: 'kente-scarf', name: 'Kente scarf' },
  { id: 'shea-butter', name: 'Shea butter' },
  { id: 'cocoa-powder', name: 'Cocoa powder' },
];

// A release must travel more than this many points to count as a swipe.
const SWIPE_THRESHOLD = 100;
const EXIT_DURATION_MS = 250;

type SwipeCardProps = {
  product: Product;
  onSwipeComplete: (product: Product, action: SwipeAction) => void;
};

function SwipeCard({ product, onSwipeComplete }: SwipeCardProps) {
  const { width } = useWindowDimensions();
  const [translateX] = useState(() => new Animated.Value(0));
  // Once a swipe has started, ignore further gestures on this card.
  const [leaving, setLeaving] = useState(false);

  const springBack = () => {
    Animated.spring(translateX, {
      toValue: 0,
      useNativeDriver: true,
    }).start();
  };

  const exitTo = (direction: 1 | -1, action: SwipeAction) => {
    setLeaving(true);
    Animated.timing(translateX, {
      toValue: direction * width * 1.5,
      duration: EXIT_DURATION_MS,
      useNativeDriver: true,
    }).start(() => onSwipeComplete(product, action));
  };

  const panResponder = PanResponder.create({
    onMoveShouldSetPanResponder: (_event, gesture) =>
      !leaving &&
      Math.abs(gesture.dx) > 5 &&
      Math.abs(gesture.dx) > Math.abs(gesture.dy),
    onPanResponderMove: Animated.event([null, { dx: translateX }], {
      useNativeDriver: true,
    }),
    onPanResponderRelease: (_event, gesture) => {
      if (gesture.dx > SWIPE_THRESHOLD) {
        exitTo(1, 'like');
      } else if (gesture.dx < -SWIPE_THRESHOLD) {
        exitTo(-1, 'skip');
      } else {
        springBack();
      }
    },
    onPanResponderTerminate: springBack,
  });

  const rotate = translateX.interpolate({
    inputRange: [-width, 0, width],
    outputRange: ['-15deg', '0deg', '15deg'],
  });

  return (
    <Animated.View
      {...panResponder.panHandlers}
      style={[styles.card, { transform: [{ translateX }, { rotate }] }]}
    >
      <Text style={styles.cardName}>{product.name}</Text>
    </Animated.View>
  );
}

export function SwipeDeck() {
  const [index, setIndex] = useState(0);
  const [message, setMessage] = useState('');

  const isDone = index >= PRODUCTS.length;

  const handleSwipeComplete = (product: Product, action: SwipeAction) => {
    setMessage(
      action === 'like' ? `Liked ${product.name}` : `Skipped ${product.name}`,
    );
    setIndex((current) => current + 1);
  };

  return (
    <View style={styles.screen}>
      <View style={styles.deck}>
        {isDone ? (
          <Text style={styles.doneText}>{"That's all for today"}</Text>
        ) : (
          <SwipeCard
            key={PRODUCTS[index].id}
            product={PRODUCTS[index]}
            onSwipeComplete={handleSwipeComplete}
          />
        )}
      </View>
      <Text style={styles.message}>{message}</Text>
    </View>
  );
}

export default SwipeDeck;

const styles = StyleSheet.create({
  screen: {
    flex: 1,
    backgroundColor: '#fff',
    paddingVertical: 48,
  },
  deck: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  card: {
    width: '80%',
    height: 380,
    borderRadius: 16,
    backgroundColor: '#FFF4E0',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
    shadowColor: '#000',
    shadowOpacity: 0.15,
    shadowRadius: 12,
    shadowOffset: { width: 0, height: 6 },
    elevation: 6,
  },
  cardName: {
    fontSize: 28,
    fontWeight: '700',
    color: '#3B2A1A',
    textAlign: 'center',
  },
  doneText: {
    fontSize: 22,
    fontWeight: '600',
    color: '#3B2A1A',
  },
  message: {
    fontSize: 18,
    textAlign: 'center',
    color: '#3B2A1A',
    minHeight: 24,
  },
});
