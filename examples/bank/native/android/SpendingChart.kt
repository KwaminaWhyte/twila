package kente.app

import android.content.Context
import android.view.View
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * `extern component SpendingChart` (bank.kn): a bar per day or week drawn
 * with a Compose Canvas. Tapping a bar sends its index to `onPick`.
 */
class SpendingChartNative : SpendingChartComponent {
    override fun make(context: Context, props: SpendingChartProps): View {
        val values = mutableStateOf(props.values)
        val labels = mutableStateOf(props.labels)
        props.watch {
            values.value = props.values
            labels.value = props.labels
        }
        return ComposeView(context).apply {
            setContent { Bars(values.value, labels.value) { i -> props.onPick(i.toLong()) } }
        }
    }
}

private val Ink = Color(0xFF0E1420)
private val Gold = Color(0xFFF5B723)
private val Muted = Color(0xFF6B6A66)

@androidx.compose.runtime.Composable
private fun Bars(values: List<Double>, labels: List<String>, onPick: (Int) -> Unit) {
    var picked by remember(values) { mutableStateOf(-1) }
    val top = values.maxOrNull()?.takeIf { it > 0 } ?: 1.0
    Column(Modifier.fillMaxSize().padding(top = 8.dp)) {
        Canvas(
            Modifier.fillMaxWidth().weight(1f).pointerInput(values) {
                detectTapGestures { at ->
                    if (values.isEmpty()) return@detectTapGestures
                    val i = (at.x / (size.width / values.size)).toInt().coerceIn(0, values.size - 1)
                    picked = i
                    onPick(i)
                }
            },
        ) {
            if (values.isEmpty()) return@Canvas
            val slot = size.width / values.size
            val bar = slot * 0.6f
            values.forEachIndexed { i, v ->
                val h = (v / top).toFloat() * size.height
                drawRoundRect(
                    color = if (i == picked) Gold else Ink,
                    topLeft = Offset(i * slot + (slot - bar) / 2, size.height - h),
                    size = Size(bar, h),
                    cornerRadius = CornerRadius(6.dp.toPx()),
                )
            }
        }
        // One slot per bar, so each label sits under its bar.
        Row(Modifier.fillMaxWidth().padding(top = 4.dp)) {
            labels.forEach { Text(it, Modifier.weight(1f), color = Muted, fontSize = 12.sp, textAlign = TextAlign.Center) }
        }
    }
}
