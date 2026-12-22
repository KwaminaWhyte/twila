import { StyleSheet, Text, View } from 'react-native';

type WelcomeProps = {
  name: string;
};

export function Welcome({ name }: WelcomeProps) {
  return (
    <View style={styles.container}>
      <Text style={styles.title}>{`Welcome, ${name}!`}</Text>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
  },
  title: {
    fontSize: 28,
    fontWeight: '700',
    color: '#111',
    textAlign: 'center',
  },
});
