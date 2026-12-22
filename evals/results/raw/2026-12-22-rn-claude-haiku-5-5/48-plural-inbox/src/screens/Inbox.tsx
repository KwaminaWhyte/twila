import { useMemo, useState } from 'react';
import { Button, StyleSheet, Text, View } from 'react-native';

import { formatNewMessagesLine, getInboxStrings } from '../i18n/inbox';

export function Inbox() {
  const [count, setCount] = useState(0);
  const strings = useMemo(() => getInboxStrings(), []);

  return (
    <View style={styles.container}>
      <Text style={styles.line}>{formatNewMessagesLine(count, strings.newMessagesLine)}</Text>
      <View style={styles.buttons}>
        <Button title={strings.newMessageButton} onPress={() => setCount((c) => c + 1)} />
        <Button title={strings.clearButton} onPress={() => setCount(0)} />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: '#fff',
    padding: 24,
  },
  line: {
    fontSize: 18,
    marginBottom: 24,
    textAlign: 'center',
  },
  buttons: {
    flexDirection: 'row',
    gap: 16,
  },
});
