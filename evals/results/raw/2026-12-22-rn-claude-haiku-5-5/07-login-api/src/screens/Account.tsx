import { StyleSheet, Text, View } from 'react-native';

type Props = {
  name: string;
};

export function Account({ name }: Props) {
  return (
    <View style={styles.container}>
      <Text style={styles.greeting}>{`Hi, ${name}`}</Text>
    </View>
  );
}

export default Account;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
  },
  greeting: {
    fontSize: 24,
    fontWeight: '600',
  },
});
