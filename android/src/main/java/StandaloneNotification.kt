package app.tauri.notification

import android.content.Context
import com.fasterxml.jackson.module.kotlin.jsonMapper

/** The standalone `show`, which reaches it through JNI. */
object StandaloneNotification {
    private const val PREFERENCES = "tauri-plugin-notification"
    private const val CONFIG = "config"

    /** Keeps the plugin's configuration for the app's other processes, which show notifications
     *  with the same settings. */
    fun saveConfig(context: Context, config: PluginConfig?) {
        context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE).edit()
            .putString(CONFIG, config?.let { jsonMapper().writeValueAsString(it) })
            .apply()
    }

    /** Shows a JSON-encoded notification at once, from any of the app's processes. */
    @JvmStatic
    fun show(context: Context, json: String) {
        val notification = jsonMapper().readValue(json, Notification::class.java)
        notification.sourceJson = json
        val manager = TauriNotificationManager(NotificationStorage(context, jsonMapper()), context, savedConfig(context))
        manager.createNotificationChannel()
        manager.schedule(notification)
    }

    private fun savedConfig(context: Context): PluginConfig? =
        context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE).getString(CONFIG, null)
            ?.let { jsonMapper().readValue(it, PluginConfig::class.java) }
}
