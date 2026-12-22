import { router } from 'expo-router';
import { Button, StyleSheet, Text, View } from 'react-native';

export function Basket() {
  return (
    <View style={styles.container}>
      <Text style={styles.title}>Your basket</Text>
      <Button title="Checkout" onPress={() => router.push('/payment')} />
    </View>
  );
}

export default Basket;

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
