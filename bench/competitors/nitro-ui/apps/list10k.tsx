// The same screen as bench/list10k.twl: 10,000 rows, each a checkbox and a
// title, in a recycled list, with a count of the ticked rows on top.
// NitroUI has no checkbox, so this draws one from two views, which is less
// work for a row than the platform's own.
import { useMemo, useState } from 'react'
import { List, ListDataSource, TapGestureRecognizer, Text, View, useSafeAreaInsets, type ListRenderers } from 'nitro-ui-renderer'

type Rows = { order: { id: number; title: string; done: boolean } }

function makeRows() {
  const rows = new ListDataSource<Rows>({
    isContentEqualByType: { order: (a, b) => a.data.done === b.data.done && a.data.title === b.data.title },
  })
  rows.replaceData(
    Array.from({ length: 10000 }, (_, i) => ({
      type: 'order' as const,
      key: String(i),
      data: { id: i, title: `Row ${i}: order #${i * 7 + 1000}`, done: false },
    })),
  )
  return rows
}

function Checkbox({ checked, onTap }: { checked: boolean; onTap: () => void }) {
  const tap = useMemo(() => new TapGestureRecognizer(), [])
  tap.onTap = onTap
  return (
    <View
      gestureRecognizers={[tap]}
      layout={{ width: 24, height: 24, justifyContent: 'center', alignItems: 'center' }}
      style={{ cornerRadius: 3, background: 0x49454fff }}
    >
      <View layout={{ width: 20, height: 20 }} style={{ cornerRadius: 2, background: checked ? 0x6750a4ff : 0xffffffff }} />
    </View>
  )
}

export function App() {
  const [rows] = useState(makeRows)
  const [finished, setFinished] = useState(0)
  const insets = useSafeAreaInsets()
  const renderers = useMemo<ListRenderers<Rows>>(
    () => ({
      order: ({ item, index }) => (
        <View layout={{ flexDirection: 'row', alignItems: 'center', gap: 12, padding: 12, height: 72 }}>
          <Checkbox
            checked={item.data.done}
            onTap={() => {
              rows.updateItem(index, { ...item, data: { ...item.data, done: !item.data.done } })
              setFinished((n) => n + (item.data.done ? -1 : 1))
            }}
          />
          <Text fontSize={16}>{item.data.title}</Text>
        </View>
      ),
    }),
    [rows],
  )
  return (
    <View layout={{ flex: 1, paddingTop: insets.top }} style={{ background: 0xffffffff }}>
      <View layout={{ paddingHorizontal: 16, paddingVertical: 8 }}>
        <Text fontSize={22}>10,000 rows</Text>
        <Text fontSize={12}>{`${finished} done`}</Text>
      </View>
      <List dataSource={rows} renderers={renderers} layout={{ flex: 1 }} />
    </View>
  )
}
