import { StyleSheet, Text, View } from 'react-native';

export function Profile() {
  return (
    <View style={styles.container}>
      <Text style={styles.title}>Your profile</Text>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
  },
  title: {
    fontSize: 24,
    fontWeight: '600',
  },
});
