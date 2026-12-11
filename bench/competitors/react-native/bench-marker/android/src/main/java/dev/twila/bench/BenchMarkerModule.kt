package dev.twila.bench

import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

// The benchmark's "content is on screen" marker: Android's `Fully drawn`
// line, as Twila's host and the Flutter apps report it.
class BenchMarkerModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("BenchMarker")

    Function("contentDrawn") {
      appContext.currentActivity?.let { a -> a.runOnUiThread { a.reportFullyDrawn() } }
      null
    }
  }
}
