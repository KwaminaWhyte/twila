import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    // "Bench: content in N ms" from process start, as Twila's host prints it.
    guard let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "BenchMarker") else { return }
    FlutterMethodChannel(name: "bench", binaryMessenger: registrar.messenger())
      .setMethodCallHandler { _, result in
        CATransaction.setCompletionBlock {
          fputs(String(format: "Bench: content in %.1f ms\n", AppDelegate.sinceProcessStart() * 1000), stdout)
          fflush(stdout)
        }
        result(nil)
      }
  }

  /// Seconds since this process started.
  static func sinceProcessStart() -> Double {
    var info = kinfo_proc()
    var size = MemoryLayout<kinfo_proc>.size
    var mib: [Int32] = [CTL_KERN, KERN_PROC, KERN_PROC_PID, getpid()]
    guard sysctl(&mib, 4, &info, &size, nil, 0) == 0 else { return -1 }
    let start = info.kp_proc.p_un.__p_starttime
    let started = Double(start.tv_sec) + Double(start.tv_usec) / 1e6
    return Date().timeIntervalSince1970 - started
  }
}
