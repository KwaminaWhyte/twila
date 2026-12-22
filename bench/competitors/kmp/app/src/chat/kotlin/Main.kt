// The same screen as bench/chat.twl: 2,000 messages in a list that opens
// at the newest one, a reply arriving every second, and a field to send
// your own.
package dev.twila.bench.kmp.chat

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.ReportDrawn
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDateTime
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme { Chat() }
            ReportDrawn()
        }
    }
}

@Immutable
class Message(val id: Int, val text: String, val mine: Boolean, val sent: LocalDateTime)

val lines = listOf(
    "Are you coming to the meeting?",
    "I'm on my way, traffic on the Spintex road",
    "Okay, no wahala. We start at 10",
    "Did you see the new designs? The colours are much better now",
    "Send me the link when you get a minute",
    "Chale, the rain this morning!",
    "Lunch at the usual place?",
    "Yes please, I'm starving",
)

/** `count` messages, a minute apart, ending now. */
fun history(count: Int): List<Message> {
    val now = LocalDateTime.now()
    return List(count) {
        Message(it, "${lines[it % lines.size]} (${it + 1})", it % 3 == 0, now.plusMinutes((it - count).toLong()))
    }
}

fun two(n: Int) = if (n < 10) "0$n" else "$n"

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Chat() {
    val messages = remember { history(2000).toMutableStateList() }
    var draft by remember { mutableStateOf("") }
    fun add(text: String, mine: Boolean) {
        messages.add(Message(messages.size, text, mine, LocalDateTime.now()))
    }
    // One message a second, as the benchmark asks.
    LaunchedEffect(Unit) {
        var arrived = 0
        while (true) {
            delay(1000)
            arrived += 1
            add(lines[arrived % lines.size], false)
        }
    }
    Scaffold(
        containerColor = Color(0xFFECE5DD),
        topBar = {
            TopAppBar(title = {
                Column {
                    Text("Ama Mensah")
                    Text("${messages.size} messages", style = MaterialTheme.typography.bodySmall)
                }
            })
        },
    ) { inner ->
        Column(Modifier.padding(inner).imePadding()) {
            // Reversed: it opens at the newest message.
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), reverseLayout = true) {
                items(messages.size, key = { messages[messages.size - 1 - it].id }) {
                    Bubble(messages[messages.size - 1 - it])
                }
            }
            Row(
                Modifier.padding(8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TextField(draft, { draft = it }, Modifier.weight(1f), placeholder = { Text("Message") })
                TextButton(enabled = draft.isNotBlank(), onClick = {
                    add(draft.trim(), true)
                    draft = ""
                }) { Text("Send") }
            }
        }
    }
}

@Composable
fun Bubble(m: Message) {
    Row(
        Modifier.fillMaxWidth().padding(4.dp),
        horizontalArrangement = if (m.mine) Arrangement.End else Arrangement.Start,
    ) {
        Column(
            Modifier
                .weight(1f, fill = false)
                .background(if (m.mine) Color(0xFFDCF8C6) else Color.White, RoundedCornerShape(10.dp))
                .padding(8.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(m.text)
            Text("${two(m.sent.hour)}:${two(m.sent.minute)}", fontSize = 12.sp)
        }
    }
}
