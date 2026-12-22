import Foundation
import NotificationServiceFFI
import Tauri
import UserNotifications

/// The app's notification service extension, which the plugin's build script
/// adds to the app's Xcode project: runs the app's
/// `#[receive_push_notification]` handler on every push, and shows what it
/// returns as `show` would, or nothing when it returns nothing.
@objc(TauriNotificationService)
class TauriNotificationService: UNNotificationServiceExtension {
  private let lock = NSLock()
  private var contentHandler: ((UNNotificationContent) -> Void)?
  private var pushContent: UNNotificationContent?

  override func didReceive(
    _ request: UNNotificationRequest,
    withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void
  ) {
    self.contentHandler = contentHandler
    pushContent = request.content
    guard
      let dataDir = appGroup().flatMap({
        FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: $0)
      })?.path,
      let push = try? JSONEncoder().encode(
        ["title": request.content.title, "body": request.content.body])
    else {
      Logger.error("TauriNotificationService: no App Group container")
      finish(fallback(), status: "fallback")
      return
    }
    guard
      let handled = tauri_plugin_notification_receive_push(
        String(decoding: push, as: UTF8.self), dataDir)
    else {
      Logger.error("TauriNotificationService: the push handler failed")
      finish(fallback(), status: "fallback")
      return
    }
    let json = String(cString: handled)
    tauri_plugin_notification_free_push(handled)
    do {
      guard let notification = try JSONDecoder().decode(Notification?.self, from: Data(json.utf8))
      else {
        finish(UNNotificationContent(), status: nil)
        return
      }
      let content = try makeNotificationContent(
        notification, pluginConfig: StoredPluginConfig.load())
      finish(content, status: "delivered")
    } catch {
      Logger.error("TauriNotificationService: \(error.localizedDescription)")
      finish(fallback(), status: "fallback")
    }
  }

  /// iOS shows the push as it came, which only the app's handler can read,
  /// unless the extension answers before its time is up.
  override func serviceExtensionTimeWillExpire() {
    finish(fallback(), status: "fallback")
  }

  private func fallback() -> UNNotificationContent {
    let content = UNMutableNotificationContent()
    content.title =
      StoredPluginConfig.load()?.iosServiceExtension?.fallbackTitle ?? "New message"
    content.sound = pushContent?.sound
    return content
  }

  /// Hands `content` to iOS, once: the handler and the timeout race. An empty
  /// content shows nothing, which the filtering entitlement allows.
  /// `status` tells the app's `willPresent` whether the content is real.
  /// What the push set and the content leaves unset, such as the `thread-id`
  /// an app groups and routes by, carries over.
  private func finish(_ content: UNNotificationContent, status: String?) {
    lock.lock()
    let handler = contentHandler
    contentHandler = nil
    lock.unlock()
    guard let handler else { return }
    guard let status, let mutable = content.mutableCopy() as? UNMutableNotificationContent else {
      handler(content)
      return
    }
    var userInfo = pushContent?.userInfo ?? [:]
    userInfo.merge(mutable.userInfo) { _, shown in shown }
    userInfo["__nse_content_status__"] = status
    mutable.userInfo = userInfo
    if let push = pushContent {
      if mutable.sound == nil { mutable.sound = push.sound }
      if mutable.threadIdentifier.isEmpty { mutable.threadIdentifier = push.threadIdentifier }
      if mutable.categoryIdentifier.isEmpty { mutable.categoryIdentifier = push.categoryIdentifier }
    }
    handler(mutable)
  }
}

/// Referenced by the extension target, so the linker keeps the class.
@_cdecl("tauri_plugin_notification_service")
func linkNotificationService() {}
