import { useState } from 'react';
import { Image, Pressable, StyleSheet, Text, View } from 'react-native';

const BASE_FOLLOWERS = 120;

export default function Profile() {
  const [isFollowing, setIsFollowing] = useState(false);
  const followers = BASE_FOLLOWERS + (isFollowing ? 1 : 0);

  return (
    <View style={styles.container}>
      <Image
        source={{ uri: 'https://picsum.photos/id/64/200' }}
        style={styles.avatar}
        accessible
        accessibilityLabel="Photo of Ama Mensah"
      />

      <Text style={styles.name} accessibilityRole="header">
        Ama Mensah
      </Text>
      <Text style={styles.subtitle}>Product designer in Accra</Text>

      <Text style={styles.followers}>{`${followers} followers`}</Text>

      <Pressable
        onPress={() => setIsFollowing((prev) => !prev)}
        accessibilityRole="button"
        accessibilityState={{ selected: isFollowing }}
        style={({ pressed }) => [
          styles.button,
          isFollowing ? styles.buttonFollowing : styles.buttonFollow,
          pressed && styles.buttonPressed,
        ]}
      >
        <Text
          style={[
            styles.buttonText,
            isFollowing ? styles.buttonTextFollowing : styles.buttonTextFollow,
          ]}
        >
          {isFollowing ? 'Following' : 'Follow'}
        </Text>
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
    paddingHorizontal: 24,
  },
  avatar: {
    width: 120,
    height: 120,
    borderRadius: 60,
    backgroundColor: '#e5e7eb',
  },
  name: {
    marginTop: 16,
    fontSize: 24,
    fontWeight: '700',
    color: '#111827',
  },
  subtitle: {
    marginTop: 4,
    fontSize: 16,
    color: '#6b7280',
    textAlign: 'center',
  },
  followers: {
    marginTop: 12,
    fontSize: 14,
    color: '#374151',
  },
  button: {
    marginTop: 20,
    minWidth: 160,
    paddingVertical: 12,
    paddingHorizontal: 24,
    borderRadius: 8,
    alignItems: 'center',
    borderWidth: 1,
  },
  buttonFollow: {
    backgroundColor: '#2563eb',
    borderColor: '#2563eb',
  },
  buttonFollowing: {
    backgroundColor: '#fff',
    borderColor: '#9ca3af',
  },
  buttonPressed: {
    opacity: 0.7,
  },
  buttonText: {
    fontSize: 16,
    fontWeight: '600',
  },
  buttonTextFollow: {
    color: '#fff',
  },
  buttonTextFollowing: {
    color: '#111827',
  },
});
