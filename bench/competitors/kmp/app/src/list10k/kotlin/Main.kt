// The same screen as bench/list10k.twl: 10,000 rows, each a checkbox and a
// title, in a lazily built list, with a count of the ticked rows on top.
package dev.twila.bench.kmp.list10k

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.ReportDrawn
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme { BigList() }
            ReportDrawn()
        }
    }
}

class Order(val id: Int, val title: String) {
    var done by mutableStateOf(false)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BigList() {
    val rows = remember { List(10_000) { Order(it, "Row $it: order #${it * 7 + 1000}") } }
    val finished by remember { derivedStateOf { rows.count { it.done } } }
    Scaffold(topBar = {
        TopAppBar(title = {
            Column {
                Text("10,000 rows")
                Text("$finished done", style = MaterialTheme.typography.bodySmall)
            }
        })
    }) { inner ->
        LazyColumn(contentPadding = inner) {
            items(rows, key = { it.id }) { row ->
                Row(
                    Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(checked = row.done, onCheckedChange = { row.done = it })
                    Text(row.title)
                }
            }
        }
    }
}
