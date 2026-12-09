// The same screen as bench/chat.twl: 2,000 messages in a list that opens
// at the newest one, a reply arriving every second, and a field to send
// your own.
import { contentDrawn } from 'bench-marker';
import { memo, useEffect, useState } from 'react';
import { Button, FlatList, StyleSheet, Text, TextInput, View } from 'react-native';

type Message = { id: number; text: string; mine: boolean; sent: Date };

const lines = [
  'Are you coming to the meeting?',
  "I'm on my way, traffic on the Spintex road",
  'Okay, no wahala. We start at 10',
  'Did you see the new designs? The colours are much better now',
  'Send me the link when you get a minute',
  'Chale, the rain this morning!',
  'Lunch at the usual place?',
  "Yes please, I'm starving",
];

/** `count` messages, a minute apart, ending now. */
function history(count: number): Message[] {
  const out: Message[] = [];
  const now = Date.now();
  for (let i = 0; i < count; i++) {
    out.push({
      id: i,
      text: `${lines[i % lines.length]} (${i + 1})`,
      mine: i % 3 === 0,
      sent: new Date(now + (i - count) * 60_000),
    });
  }
  return out;
}

const two = (n: number) => (n < 10 ? `0${n}` : `${n}`);

const Bubble = memo(function Bubble({ m, first }: { m: Message; first: boolean }) {
  return (
    <View style={[styles.row, m.mine ? styles.right : styles.left]} onLayout={first ? contentDrawn : undefined}>
      <View style={[styles.bubble, m.mine ? styles.mine : styles.theirs]}>
        <Text>{m.text}</Text>
        <Text style={styles.small}>
          {two(m.sent.getHours())}:{two(m.sent.getMinutes())}
        </Text>
      </View>
    </View>
  );
});

export default function App() {
  // Newest first, for an inverted list: it opens at the newest message.
  const [messages, setMessages] = useState(() => history(2000).reverse());
  const [draft, setDraft] = useState('');

  const add = (text: string, mine: boolean) =>
    setMessages((ms) => [{ id: ms.length, text, mine, sent: new Date() }, ...ms]);

  // One message a second, as the benchmark asks.
  useEffect(() => {
    let arrived = 0;
    const timer = setInterval(() => {
      arrived += 1;
      add(lines[arrived % lines.length], false);
    }, 1000);
    return () => clearInterval(timer);
  }, []);

  return (
    <View style={styles.page}>
      <View style={styles.header}>
        <Text style={styles.title}>Ama Mensah</Text>
        <Text style={styles.subtitle}>{messages.length} messages</Text>
      </View>
      <FlatList
        inverted
        data={messages}
        keyExtractor={(m) => String(m.id)}
        renderItem={({ item, index }) => <Bubble m={item} first={index === 0} />}
      />
      <View style={styles.compose}>
        <TextInput style={styles.field} placeholder="Message" value={draft} onChangeText={setDraft} />
        <Button
          title="Send"
          disabled={draft.trim() === ''}
          onPress={() => {
            add(draft.trim(), true);
            setDraft('');
          }}
        />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1, backgroundColor: '#ECE5DD' },
  header: { paddingHorizontal: 16, paddingTop: 48, paddingBottom: 8, backgroundColor: '#fff' },
  title: { fontSize: 20, fontWeight: '700' },
  subtitle: { fontSize: 13, color: '#666' },
  row: { flexDirection: 'row', padding: 4 },
  left: { justifyContent: 'flex-start' },
  right: { justifyContent: 'flex-end' },
  bubble: { padding: 8, borderRadius: 10, gap: 2, maxWidth: '80%' },
  mine: { backgroundColor: '#DCF8C6' },
  theirs: { backgroundColor: '#FFFFFF' },
  small: { fontSize: 12, color: '#555' },
  compose: { flexDirection: 'row', gap: 8, padding: 8, paddingBottom: 24, backgroundColor: '#fff' },
  field: { flex: 1, borderWidth: 1, borderColor: '#ccc', borderRadius: 8, paddingHorizontal: 8 },
});
