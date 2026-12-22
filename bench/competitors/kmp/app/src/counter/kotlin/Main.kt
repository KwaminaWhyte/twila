// The same screen as examples/counter.twl: a title and a button.
package dev.twila.bench.kmp.counter

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.ReportDrawn
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.*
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
            MaterialTheme { Surface { Counter() } }
            // `Fully drawn` in logcat, as the other apps report it.
            ReportDrawn()
        }
    }
}

@Composable
fun Counter() {
    var count by remember { mutableIntStateOf(0) }
    Column(
        Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text("Tapped $count times", style = MaterialTheme.typography.headlineMedium)
        Button(onClick = { count += 1 }) { Text("Tap me") }
        if (count > 0) TextButton(onClick = { count = 0 }) { Text("Reset") }
    }
}
