// The same screen as bench/chat.twl: 2,000 messages in a list that opens
// at the newest one, a reply arriving every second, and a field to send
// your own.
import { useEffect, useMemo, useRef, useState } from 'react'
import {
  List, ListDataSource, TapGestureRecognizer, Text, TextInput, View, useKeyboardInset, useSafeAreaInsets,
  type ListRenderers, type TextInputRef,
} from 'nitro-ui-renderer'

type Message = { text: string; mine: boolean; sent: Date }
type Rows = { message: Message }

const lines = [
  'Are you coming to the meeting?',
  "I'm on my way, traffic on the Spintex road",
  'Okay, no wahala. We start at 10',
  'Did you see the new designs? The colours are much better now',
  'Send me the link when you get a minute',
  'Chale, the rain this morning!',
  'Lunch at the usual place?',
  "Yes please, I'm starving",
]

const row = (id: number, data: Message) => ({ type: 'message' as const, key: String(id), data })

/** `count` messages, a minute apart, ending now. */
function history(count: number) {
  const now = Date.now()
  const source = new ListDataSource<Rows>({ isContentEqualByType: { message: (a, b) => a.data === b.data } })
  source.replaceData(
    Array.from({ length: count }, (_, i) =>
      row(i, {
        text: `${lines[i % lines.length]} (${i + 1})`,
        mine: i % 3 === 0,
        sent: new Date(now + (i - count) * 60000),
      }),
    ),
  )
  return source
}

const two = (n: number) => (n < 10 ? `0${n}` : `${n}`)

const renderers: ListRenderers<Rows> = {
  message: ({ item }) => {
    const m = item.data
    return (
      <View layout={{ flexDirection: 'row', justifyContent: m.mine ? 'flex-end' : 'flex-start', padding: 4 }}>
        <View layout={{ padding: 8, gap: 2, flexShrink: 1 }} style={{ cornerRadius: 10, background: m.mine ? 0xdcf8c6ff : 0xffffffff }}>
          <Text fontSize={16}>{m.text}</Text>
          <Text fontSize={12}>{`${two(m.sent.getHours())}:${two(m.sent.getMinutes())}`}</Text>
        </View>
      </View>
    )
  },
}

export function App() {
  const [messages] = useState(() => history(2000))
  const [count, setCount] = useState(2000)
  const [draft, setDraft] = useState('')
  const field = useRef<TextInputRef>(null)
  const insets = useSafeAreaInsets()
  const keyboard = useKeyboardInset()

  function add(text: string, mine: boolean) {
    messages.insertItem(messages.itemCount, row(messages.itemCount, { text, mine, sent: new Date() }))
    setCount(messages.itemCount)
  }

  // One message a second, as the benchmark asks.
  useEffect(() => {
    let arrived = 0
    const timer = setInterval(() => {
      arrived += 1
      add(lines[arrived % lines.length]!, false)
    }, 1000)
    return () => clearInterval(timer)
  }, [])

  const send = useMemo(() => new TapGestureRecognizer(), [])
  send.onTap = () => {
    if (draft.trim() === '') return
    add(draft.trim(), true)
    field.current?.setText('')
    setDraft('')
  }

  return (
    <View layout={{ flex: 1, paddingTop: insets.top, paddingBottom: insets.bottom + keyboard }} style={{ background: 0xece5ddff }}>
      <View layout={{ paddingHorizontal: 16, paddingVertical: 8 }} style={{ background: 0xffffffff }}>
        <Text fontSize={22}>Ama Mensah</Text>
        <Text fontSize={12}>{`${count} messages`}</Text>
      </View>
      <List
        dataSource={messages}
        renderers={renderers}
        anchorItem={{ type: 'message', key: String(count - 1), alignment: 1 }}
        layout={{ flex: 1 }}
      />
      <View layout={{ flexDirection: 'row', alignItems: 'center', gap: 8, padding: 8 }}>
        <TextInput ref={field} placeholder="Message" layout={{ flex: 1, padding: 12 }} style={{ background: 0xffffffff, cornerRadius: 8 }} onTextChanged={(c) => setDraft(c.text)} />
        <View gestureRecognizers={[send]} layout={{ padding: 12 }}>
          <Text color={draft.trim() === '' ? 0x00000060 : 0x6750a4ff}>Send</Text>
        </View>
      </View>
    </View>
  )
}
