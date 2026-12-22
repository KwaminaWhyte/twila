import { router } from 'expo-router';
import { Button, StyleSheet, Text, View } from 'react-native';

export function Payment() {
  return (
    <View style={styles.container}>
      <Text style={styles.title}>Pay GHS 50</Text>
      <Button title="Pay now" onPress={() => router.push('/done')} />
    </View>
  );
}

export default Payment;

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
