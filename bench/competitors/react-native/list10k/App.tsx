// The same screen as bench/list10k.twl: 10,000 rows, each a checkbox and a
// title, in a recycling list, with a count of the ticked rows on top.
import { contentDrawn } from 'bench-marker';
import { memo, useCallback, useMemo, useState } from 'react';
import { FlatList, Pressable, StyleSheet, Text, View } from 'react-native';

type Order = { id: number; title: string; done: boolean };

function makeRows(n: number): Order[] {
  const rows: Order[] = [];
  for (let i = 0; i < n; i++) {
    rows.push({ id: i, title: `Row ${i}: order #${i * 7 + 1000}`, done: false });
  }
  return rows;
}

type RowProps = { row: Order; toggle: (id: number) => void; first: boolean };

const Row = memo(function Row({ row, toggle, first }: RowProps) {
  return (
    <View style={styles.row} onLayout={first ? contentDrawn : undefined}>
      <Pressable
        accessibilityRole="checkbox"
        accessibilityState={{ checked: row.done }}
        onPress={() => toggle(row.id)}
        style={[styles.box, row.done && styles.ticked]}
      >
        {row.done && <Text style={styles.tick}>✓</Text>}
      </Pressable>
      <Text>{row.title}</Text>
    </View>
  );
});

export default function App() {
  const [rows, setRows] = useState(() => makeRows(10000));
  const finished = useMemo(() => rows.filter((r) => r.done).length, [rows]);
  const toggle = useCallback(
    (id: number) => setRows((rs) => rs.map((r) => (r.id === id ? { ...r, done: !r.done } : r))),
    [],
  );
  return (
    <View style={styles.page}>
      <View style={styles.header}>
        <Text style={styles.title}>10,000 rows</Text>
        <Text style={styles.subtitle}>{finished} done</Text>
      </View>
      <FlatList
        data={rows}
        keyExtractor={(r) => String(r.id)}
        renderItem={({ item, index }) => <Row row={item} toggle={toggle} first={index === 0} />}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1, backgroundColor: '#fff' },
  header: { paddingHorizontal: 16, paddingTop: 48, paddingBottom: 8 },
  title: { fontSize: 28, fontWeight: '700' },
  subtitle: { fontSize: 14, color: '#666' },
  row: { flexDirection: 'row', alignItems: 'center', gap: 12, padding: 12 },
  box: { width: 22, height: 22, borderRadius: 4, borderWidth: 2, borderColor: '#888', alignItems: 'center', justifyContent: 'center' },
  ticked: { backgroundColor: '#2563eb', borderColor: '#2563eb' },
  tick: { color: '#fff', fontSize: 14, lineHeight: 16 },
});
