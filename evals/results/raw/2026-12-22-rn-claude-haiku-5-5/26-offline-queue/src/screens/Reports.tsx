import { useState } from 'react';
import { Button, KeyboardAvoidingView, Platform, StyleSheet, Text, TextInput, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { useReportQueue } from '../hooks/useReportQueue';

export function Reports() {
  const insets = useSafeAreaInsets();
  const { pendingCount, send } = useReportQueue();
  const [text, setText] = useState('');

  const report = text.trim();
  const canSend = report.length > 0;

  const handleSend = async () => {
    if (!canSend) return;

    try {
      await send(report);
      // Clear the field once the report is saved. If the value changed while saving, keep the newer text.
      setText((current) => (current.trim() === report ? '' : current));
    } catch {
      // Could not save the report: keep the text so it can be sent again.
    }
  };

  const status =
    pendingCount === null
      ? ''
      : pendingCount === 0
        ? 'All sent'
        : `${pendingCount} waiting to send`;

  return (
    <KeyboardAvoidingView
      style={styles.flex}
      behavior={Platform.OS === 'ios' ? 'padding' : undefined}
    >
      <View style={[styles.container, { paddingBottom: insets.bottom + 16 }]}>
        <Text style={styles.label}>What happened?</Text>
        <TextInput
          accessibilityLabel="What happened?"
          style={styles.input}
          value={text}
          onChangeText={setText}
          multiline
          textAlignVertical="top"
        />
        <Button title="Send" onPress={handleSend} disabled={!canSend} />
        <Text style={styles.status}>{status}</Text>
      </View>
    </KeyboardAvoidingView>
  );
}

export default Reports;

const styles = StyleSheet.create({
  flex: {
    flex: 1,
    backgroundColor: '#fff',
  },
  container: {
    flex: 1,
    padding: 16,
    gap: 12,
  },
  label: {
    fontSize: 16,
    fontWeight: '600',
  },
  input: {
    flex: 1,
    borderWidth: StyleSheet.hairlineWidth,
    borderColor: '#999',
    borderRadius: 8,
    padding: 12,
    fontSize: 16,
  },
  status: {
    textAlign: 'center',
    color: '#555',
  },
});
