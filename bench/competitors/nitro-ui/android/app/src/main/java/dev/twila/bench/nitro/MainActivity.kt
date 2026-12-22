package dev.twila.bench.nitro

import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import com.margelo.nitroui.runtime.NitroActivity

class MainActivity : NitroActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // `Fully drawn` in logcat, at the first frame with the app's views
        // in it, as the other apps report it.
        val root = window.decorView
        root.viewTreeObserver.addOnDrawListener(object : ViewTreeObserver.OnDrawListener {
            var done = false
            override fun onDraw() {
                val content = findViewById<View>(android.R.id.content)
                if (done || count(content) < 5) return
                done = true
                root.post {
                    root.viewTreeObserver.removeOnDrawListener(this)
                    reportFullyDrawn()
                }
            }
        })
    }

    private fun count(v: View): Int =
        1 + if (v is ViewGroup) (0 until v.childCount).sumOf { count(v.getChildAt(it)) } else 0
}
