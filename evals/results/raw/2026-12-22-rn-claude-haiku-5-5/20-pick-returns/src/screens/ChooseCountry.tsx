import { router } from 'expo-router';
import { Pressable, StyleSheet, Text, View } from 'react-native';

const COUNTRIES = ['Ghana', 'Nigeria', 'Kenya', 'South Africa'];

export function ChooseCountry() {
  return (
    <View style={styles.container}>
      {COUNTRIES.map((country) => (
        <Pressable
          key={country}
          accessibilityRole="button"
          style={({ pressed }) => [styles.row, pressed && styles.rowPressed]}
          onPress={() => router.dismissTo({ pathname: '/', params: { country } })}
        >
          <Text style={styles.rowText}>{country}</Text>
        </Pressable>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    paddingTop: 16,
  },
  row: {
    paddingVertical: 16,
    paddingHorizontal: 24,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#ddd',
  },
  rowPressed: {
    backgroundColor: '#f2f2f2',
  },
  rowText: {
    fontSize: 17,
  },
});
