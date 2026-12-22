//! Showing a notification from any of the app's processes: an app extension,
//! a background service, a push handler.

use crate::{Error, NotificationData, Result};

/// Shows `notification` now, without an `AppHandle`, through the same native
/// code and with the same configuration as the builder's `show`. iOS and
/// Android only.
///
/// Unlike the builder's, it cannot know what the app is showing, so it never
/// holds back a notification for the screen the user is on.
///
/// On iOS, an app extension uses the plugin's configuration when it shares
/// the App Group `group.<app bundle id>` with the app. On Android it needs
/// `ndk-context` initialized in the calling process, which panics otherwise:
/// Tauri does it when the activity starts, and the app's `JNI_OnLoad` can do
/// it in every other process.
pub fn show(notification: &NotificationData) -> Result<()> {
    let json = serde_json::to_string(notification).map_err(|err| Error::Show(err.to_string()))?;
    imp::show(&json)
}

#[cfg(target_os = "ios")]
mod imp {
    use std::ffi::{c_char, c_void, CStr, CString};

    use crate::{Error, Result};

    unsafe extern "C" {
        /// The plugin's Swift package exports it.
        fn tauri_plugin_notification_show(json: *const c_char) -> *mut c_char;
        fn free(ptr: *mut c_void);
    }

    pub fn show(json: &str) -> Result<()> {
        let json = CString::new(json).map_err(|err| Error::Show(err.to_string()))?;
        let failure = unsafe { tauri_plugin_notification_show(json.as_ptr()) };
        if failure.is_null() {
            return Ok(());
        }
        let message = unsafe { CStr::from_ptr(failure) }.to_string_lossy().into_owned();
        unsafe { free(failure.cast()) };
        Err(Error::Show(message))
    }
}

#[cfg(target_os = "android")]
mod imp {
    use jni::{
        objects::{JClass, JObject, JValue},
        JNIEnv, JavaVM,
    };

    use crate::{Error, Result};

    const CLASS: &str = "app.tauri.notification.StandaloneNotification";

    pub fn show(json: &str) -> Result<()> {
        let android = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(android.vm().cast()) }.map_err(show_error)?;
        let mut env = vm.attach_current_thread().map_err(show_error)?;
        let context = unsafe { JObject::from_raw(android.context().cast()) };
        call_kotlin(&mut env, &context, json).map_err(|err| match err {
            jni::errors::Error::JavaException => Error::Show(take_exception(&mut env)),
            err => show_error(err),
        })
    }

    fn call_kotlin(env: &mut JNIEnv, context: &JObject, json: &str) -> jni::errors::Result<()> {
        // FindClass cannot see the app's classes from a thread Rust started.
        let loader = env
            .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name = env.new_string(CLASS)?;
        let class: JClass = env
            .call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?
            .into();
        let json = env.new_string(json)?;
        env.call_static_method(
            &class,
            "show",
            "(Landroid/content/Context;Ljava/lang/String;)V",
            &[JValue::Object(context), JValue::Object(&json)],
        )?;
        Ok(())
    }

    /// Clears the pending Java exception and describes it.
    fn take_exception(env: &mut JNIEnv) -> String {
        let Ok(exception) = env.exception_occurred() else {
            return "a Java exception".into();
        };
        let _ = env.exception_clear();
        env.call_method(&exception, "toString", "()Ljava/lang/String;", &[])
            .and_then(|text| text.l())
            .and_then(|text| env.get_string(&text.into()).map(String::from))
            .unwrap_or_else(|_| "a Java exception".into())
    }

    fn show_error(err: jni::errors::Error) -> Error {
        Error::Show(err.to_string())
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod imp {
    use crate::{Error, Result};

    pub fn show(_json: &str) -> Result<()> {
        Err(Error::Show("only available on iOS and Android".into()))
    }
}
