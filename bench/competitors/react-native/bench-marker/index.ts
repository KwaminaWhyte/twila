// Tells the benchmark when the first screen's content is drawn: Android's
// `Fully drawn` (reportFullyDrawn) and, on iOS, a "Bench: content in N ms"
// line counted from process start, the same way the Twila hosts do it.
import { requireNativeModule } from 'expo-modules-core';

const Marker = requireNativeModule('BenchMarker');
let sent = false;

export function contentDrawn() {
  if (sent) return;
  sent = true;
  // After the frame that shows the content.
  requestAnimationFrame(() => Marker.contentDrawn());
}
