// The same screen as examples/counter.twl: a title and a button.
// NitroUI has no button of its own, so this is a view with a tap.
import { useMemo, useState } from 'react'
import { TapGestureRecognizer, Text, View } from 'nitro-ui-renderer'

function Button({ label, plain, onTap }: { label: string; plain?: boolean; onTap: () => void }) {
  const tap = useMemo(() => new TapGestureRecognizer(), [])
  tap.onTap = onTap
  return (
    <View
      gestureRecognizers={[tap]}
      style={{ cornerRadius: 20, background: plain ? undefined : 0x6750a4ff }}
      layout={{ paddingVertical: 10, paddingHorizontal: 24 }}
    >
      <Text color={plain ? 0x6750a4ff : 0xffffffff}>{label}</Text>
    </View>
  )
}

export function App() {
  const [count, setCount] = useState(0)
  return (
    <View layout={{ flex: 1, justifyContent: 'center', alignItems: 'center', gap: 16 }} style={{ background: 0xffffffff }}>
      <Text fontSize={28}>{`Tapped ${count} times`}</Text>
      <Button label="Tap me" onTap={() => setCount((c) => c + 1)} />
      {count > 0 ? <Button label="Reset" plain onTap={() => setCount(0)} /> : null}
    </View>
  )
}
