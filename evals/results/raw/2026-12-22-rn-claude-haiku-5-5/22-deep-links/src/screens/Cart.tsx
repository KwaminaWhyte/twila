import { StyleSheet, Text, View } from 'react-native';

export function Cart() {
  return (
    <View style={styles.container}>
      <Text>Your cart is empty</Text>
    </View>
  );
}

export default Cart;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
  },
});
