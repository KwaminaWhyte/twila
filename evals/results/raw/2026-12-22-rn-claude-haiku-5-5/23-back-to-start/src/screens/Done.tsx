import { router } from 'expo-router';
import { Button, StyleSheet, Text, View } from 'react-native';

export function Done() {
  return (
    <View style={styles.container}>
      <Text style={styles.title}>Order placed</Text>
      {/* dismissTo pops Done and Payment, landing back on the Basket route ('/') */}
      <Button title="Back to shop" onPress={() => router.dismissTo('/')} />
    </View>
  );
}

export default Done;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 16,
  },
  title: {
    fontSize: 24,
    fontWeight: '600',
  },
});
