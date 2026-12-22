import { useState } from 'react';
import { Animated, Image, Pressable, StyleSheet, Text, View } from 'react-native';

const PHOTO_URL = 'https://picsum.photos/id/1025/600/400';
const PHOTO_DESCRIPTION = 'A dog in a blanket';
const BASE_LIKES = 12;

export default function PhotoPost() {
  const [liked, setLiked] = useState(false);
  // Created once per mount; the initializer runs only on the first render.
  const [heartScale] = useState(() => new Animated.Value(1));

  const likeCount = BASE_LIKES + (liked ? 1 : 0);
  const buttonLabel = liked ? 'Unlike' : 'Like';

  const handlePress = () => {
    setLiked((prev) => !prev);

    // Pop the heart bigger, then let a spring settle it back to rest.
    heartScale.stopAnimation();
    heartScale.setValue(1);
    Animated.sequence([
      Animated.spring(heartScale, {
        toValue: 1.4,
        friction: 3,
        tension: 200,
        useNativeDriver: true,
      }),
      Animated.spring(heartScale, {
        toValue: 1,
        friction: 3,
        tension: 120,
        useNativeDriver: true,
      }),
    ]).start();
  };

  return (
    <View style={styles.container}>
      <Image
        source={{ uri: PHOTO_URL }}
        style={styles.photo}
        accessibilityLabel={PHOTO_DESCRIPTION}
      />

      <View style={styles.footer}>
        <Text style={styles.likeCount}>{`${likeCount} likes`}</Text>

        <Pressable
          onPress={handlePress}
          accessibilityRole="button"
          accessibilityLabel={buttonLabel}
          style={({ pressed }) => [styles.likeButton, pressed && styles.pressed]}
        >
          <Animated.Text
            style={[
              styles.heart,
              liked && styles.heartLiked,
              { transform: [{ scale: heartScale }] },
            ]}
          >
            ♥
          </Animated.Text>
          <Text style={styles.likeLabel}>{buttonLabel}</Text>
        </Pressable>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
  },
  photo: {
    width: '100%',
    aspectRatio: 600 / 400,
    backgroundColor: '#eee',
  },
  footer: {
    paddingHorizontal: 16,
    paddingVertical: 12,
    gap: 12,
  },
  likeCount: {
    fontSize: 16,
    fontWeight: '600',
    color: '#111',
  },
  likeButton: {
    flexDirection: 'row',
    alignItems: 'center',
    alignSelf: 'flex-start',
    gap: 8,
    paddingHorizontal: 14,
    paddingVertical: 8,
    borderRadius: 20,
    borderWidth: StyleSheet.hairlineWidth,
    borderColor: '#ccc',
  },
  pressed: {
    opacity: 0.6,
  },
  heart: {
    fontSize: 22,
    color: '#888',
  },
  heartLiked: {
    color: '#e0245e',
  },
  likeLabel: {
    fontSize: 16,
    color: '#111',
  },
});
