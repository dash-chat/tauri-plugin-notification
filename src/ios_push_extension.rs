//! What the plugin's iOS notification service extension
//! (`ios/NotificationService/NotificationService.swift`) calls through the entry point
//! `#[receive_push_notification]` exports from the app: the app's handler.

use std::ffi::{c_char, CStr, CString};

use crate::{NotificationData, ReceivePushNotificationContext};

pub type PushHandler =
    fn(NotificationData, ReceivePushNotificationContext) -> Option<NotificationData>;

/// Runs `handler` on the JSON-encoded notification iOS delivered. Returns
/// the notification to show instead, JSON-encoded, or JSON `null` to show
/// none; a null pointer when the handler panicked or the notification could
/// not be read, for the extension to show its fallback.
///
/// # Safety
/// Both arguments must be valid, NUL-terminated strings.
pub unsafe fn receive(
    notification: *const c_char,
    data_dir: *const c_char,
    handler: PushHandler,
) -> *mut c_char {
    let notification = unsafe { CStr::from_ptr(notification) }.to_string_lossy();
    let data_dir = unsafe { CStr::from_ptr(data_dir) }.to_string_lossy();
    let Ok(notification) = serde_json::from_str::<NotificationData>(&notification) else {
        return std::ptr::null_mut();
    };
    let context = ReceivePushNotificationContext {
        data_dir: data_dir.as_ref().into(),
    };
    // Unwinding out of an `extern "C"` function aborts the extension, and iOS
    // then shows the push as it was sent.
    let Ok(handled) = std::panic::catch_unwind(|| handler(notification, context)) else {
        return std::ptr::null_mut();
    };
    serde_json::to_string(&handled.and_then(showable))
        .ok()
        .and_then(|json| CString::new(json).ok())
        .map_or(std::ptr::null_mut(), CString::into_raw)
}

/// None for a notification with nothing to show; the plugin's Swift needs a
/// title.
fn showable(mut notification: NotificationData) -> Option<NotificationData> {
    let empty = |text: &Option<String>| text.as_deref().unwrap_or_default().is_empty();
    if empty(&notification.title) && empty(&notification.body) {
        return None;
    }
    notification.title.get_or_insert_with(String::new);
    Some(notification)
}

/// # Safety
/// `json` must come from [`receive`], and be freed once.
pub unsafe fn free(json: *mut c_char) {
    if !json.is_null() {
        drop(unsafe { CString::from_raw(json) });
    }
}
