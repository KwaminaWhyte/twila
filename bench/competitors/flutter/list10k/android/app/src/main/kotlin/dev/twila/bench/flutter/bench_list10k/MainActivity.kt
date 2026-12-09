package dev.twila.bench.flutter.bench_list10k

import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        // `Fully drawn` in logcat, counted from the launch intent, as
        // Twila's host reports it.
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "bench")
            .setMethodCallHandler { call, result ->
                if (call.method == "contentDrawn") reportFullyDrawn()
                result.success(null)
            }
    }
}
