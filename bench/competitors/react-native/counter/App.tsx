// The same screen as examples/counter.twl: a title and a button.
import { contentDrawn } from 'bench-marker';
import { useState } from 'react';
import { Button, StyleSheet, Text, View } from 'react-native';

export default function App() {
  const [count, setCount] = useState(0);
  return (
    <View style={styles.page} onLayout={contentDrawn}>
      <Text style={styles.title}>Tapped {count} times</Text>
      <Button title="Tap me" onPress={() => setCount(count + 1)} />
      {count > 0 && <Button title="Reset" onPress={() => setCount(0)} />}
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1, alignItems: 'center', justifyContent: 'center', gap: 16, backgroundColor: '#fff' },
  title: { fontSize: 28, fontWeight: '600' },
});
