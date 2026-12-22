import Foundation
import UserNotifications

/// The plugin's configuration, saved when the app loads the plugin so that
/// its extensions show notifications with the same settings. They can read
/// it when the app and they share the App Group `group.<app bundle id>`.
enum StoredPluginConfig {
  private static let key = "tauri-plugin-notification.config"

  static func save(_ config: NotificationPluginConfig?) {
    guard let defaults = sharedDefaults() else { return }
    defaults.set(config.flatMap { try? JSONEncoder().encode($0) }, forKey: key)
  }

  static func load() -> NotificationPluginConfig? {
    guard let data = sharedDefaults()?.data(forKey: key) else { return nil }
    return try? JSONDecoder().decode(NotificationPluginConfig.self, from: data)
  }

  private static func sharedDefaults() -> UserDefaults? {
    appGroup().flatMap { UserDefaults(suiteName: $0) }
  }
}

/// `group.<app bundle id>`, from the app or any of its extensions.
public func appGroup() -> String? {
  var app = Bundle.main.bundleURL
  if app.pathExtension == "appex" {
    app = app.deletingLastPathComponent().deletingLastPathComponent()
  }
  return Bundle(url: app)?.bundleIdentifier.map { "group.\($0)" }
}

/// What `show` would show for a JSON-encoded notification, or nil for JSON
/// `null`.
public func standaloneContent(json: String) throws -> UNNotificationContent? {
  guard let notification = try JSONDecoder().decode(Notification?.self, from: Data(json.utf8))
  else { return nil }
  return try makeNotificationContent(notification, pluginConfig: StoredPluginConfig.load())
}

/// The title of the notification shown when the push handler fails.
public func pushFallbackTitle() -> String {
  StoredPluginConfig.load()?.iosServiceExtension?.fallbackTitle ?? "New message"
}

/// The standalone `show`: shows a JSON-encoded notification at once. Returns
/// nil, or why it could not, which the caller frees.
@_cdecl("tauri_plugin_notification_show")
func showStandalone(json: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
  do {
    let notification = try JSONDecoder().decode(
      Notification.self, from: Data(String(cString: json).utf8))
    let added = DispatchSemaphore(value: 0)
    var failure: Error?
    _ = try postNotification(notification, pluginConfig: StoredPluginConfig.load()) { error in
      failure = error
      added.signal()
    }
    added.wait()
    if let failure { throw failure }
    return nil
  } catch {
    return strdup(error.localizedDescription)
  }
}
