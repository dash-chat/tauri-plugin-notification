// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use std::{collections::HashMap, fmt::Display};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as DeError};

use url::Url;

/// Tauri plugin config (deserialized from `plugins.notification` in
/// `tauri.conf.json`). All fields are optional and ignored on desktop —
/// they configure the mobile plugin's default notification channel
/// (Android) and per-notification interruption/sound defaults (iOS).
///
/// Deserializes from a JSON object or from `null` / absent (treated as
/// `Config::default()`) so apps don't have to add a stub
/// `"notification": {}` entry to `tauri.conf.json`.
#[derive(Debug, Default, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// Notification urgency. One of "min", "low", "default", "high", "max".
    /// Cross-platform: Android `IMPORTANCE_*`, iOS `interruptionLevel`.
    pub priority: Option<String>,
    /// Default sound. "default" or a bundled resource name. Cross-platform.
    pub sound: Option<String>,
    /// Android-only. Small status-bar icon resource name.
    pub icon: Option<String>,
    /// Android-only. Notification accent color (hex).
    pub icon_color: Option<String>,
    /// Android-only. Vibration pattern: [off, on, off, on, ...] ms.
    pub vibration_pattern: Option<Vec<u64>>,
    /// Android-only. LED color (hex).
    pub light_color: Option<String>,
}

impl<'de> Deserialize<'de> for Config {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Default, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        struct Inner {
            priority: Option<String>,
            sound: Option<String>,
            icon: Option<String>,
            icon_color: Option<String>,
            vibration_pattern: Option<Vec<u64>>,
            light_color: Option<String>,
        }

        let inner = Option::<Inner>::deserialize(deserializer)?.unwrap_or_default();
        Ok(Config {
            priority: inner.priority,
            sound: inner.sound,
            icon: inner.icon,
            icon_color: inner.icon_color,
            vibration_pattern: inner.vibration_pattern,
            light_color: inner.light_color,
        })
    }
}

/// A media file attached to a notification.
///
/// Attachments are only used on mobile; desktop notifications ignore them.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    id: String,
    url: Url,
}

impl Attachment {
    /// Creates a new attachment with the given identifier and URL.
    ///
    /// The URL accepts the `asset` and `file` protocols.
    pub fn new(id: impl Into<String>, url: Url) -> Self {
        Self { id: id.into(), url }
    }
}

/// The set of date fields a notification must match to be delivered.
///
/// Fields left as [`None`] match any value, so the notification fires on every date
/// whose remaining components match. Used by [`Schedule::Interval`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleInterval {
    /// The year the notification fires on.
    pub year: Option<u8>,
    /// The month of the year the notification fires on.
    pub month: Option<u8>,
    /// The day of the month the notification fires on.
    pub day: Option<u8>,
    /// The day of the week the notification fires on.
    ///
    /// 1 - Sunday, 2 - Monday, 3 - Tuesday, 4 - Wednesday, 5 - Thursday, 6 - Friday, 7 - Saturday.
    pub weekday: Option<u8>,
    /// The hour of the day the notification fires on, in the 24-hour clock.
    pub hour: Option<u8>,
    /// The minute of the hour the notification fires on.
    pub minute: Option<u8>,
    /// The second of the minute the notification fires on.
    pub second: Option<u8>,
}

/// The unit of the repeating interval used by [`Schedule::Every`].
///
/// It is serialized as its lowercase camelCase name, e.g. `twoWeeks`.
#[derive(Debug, Clone)]
pub enum ScheduleEvery {
    /// Repeats every year.
    ///
    /// On Android a year is approximated as 52 weeks.
    Year,
    /// Repeats every month.
    ///
    /// On Android a month is approximated as 30 days.
    Month,
    /// Repeats every two weeks.
    TwoWeeks,
    /// Repeats every week.
    Week,
    /// Repeats every day.
    Day,
    /// Repeats every hour.
    Hour,
    /// Repeats every minute.
    Minute,
    /// Repeats every second.
    ///
    /// Not supported on iOS, where repeating triggers must be at least a minute apart.
    Second,
}

impl Display for ScheduleEvery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Year => "year",
                Self::Month => "month",
                Self::TwoWeeks => "twoWeeks",
                Self::Week => "week",
                Self::Day => "day",
                Self::Hour => "hour",
                Self::Minute => "minute",
                Self::Second => "second",
            }
        )
    }
}

impl Serialize for ScheduleEvery {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.to_string().as_ref())
    }
}

impl<'de> Deserialize<'de> for ScheduleEvery {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        match s.to_lowercase().as_str() {
            "year" => Ok(Self::Year),
            "month" => Ok(Self::Month),
            "twoweeks" => Ok(Self::TwoWeeks),
            "week" => Ok(Self::Week),
            "day" => Ok(Self::Day),
            "hour" => Ok(Self::Hour),
            "minute" => Ok(Self::Minute),
            "second" => Ok(Self::Second),
            _ => Err(DeError::custom(format!("unknown every kind '{s}'"))),
        }
    }
}

/// Defines when a notification is delivered.
///
/// Scheduling is only implemented on mobile; the desktop implementation delivers the
/// notification immediately and ignores the schedule.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Schedule {
    /// Fires at a specific date and time, which must be in the future.
    #[serde(rename_all = "camelCase")]
    At {
        /// The date and time the notification fires at, serialized as an ISO-8601 string.
        #[serde(
            serialize_with = "iso8601::serialize",
            deserialize_with = "time::serde::iso8601::deserialize"
        )]
        date: time::OffsetDateTime,
        /// Whether the notification keeps repeating, using the duration between the moment it is
        /// scheduled and `date` as the interval. Defaults to `false`.
        ///
        /// The interval must be at least one minute on iOS.
        #[serde(default)]
        repeating: bool,
        /// Whether the notification is allowed to fire while the device is in low-power idle
        /// (Doze) mode. Defaults to `false`.
        ///
        /// Only used on Android.
        #[serde(default)]
        allow_while_idle: bool,
    },
    /// Fires whenever the current date matches every field set on the given interval.
    #[serde(rename_all = "camelCase")]
    Interval {
        /// The date fields the current date must match for the notification to fire.
        interval: ScheduleInterval,
        /// Whether the notification is allowed to fire while the device is in low-power idle
        /// (Doze) mode. Defaults to `false`.
        ///
        /// Only used on Android.
        #[serde(default)]
        allow_while_idle: bool,
    },
    /// Fires repeatedly, once every `count` times the given interval unit.
    #[serde(rename_all = "camelCase")]
    Every {
        /// The unit of the repeating interval.
        interval: ScheduleEvery,
        /// How many interval units elapse between each notification.
        count: u8,
        /// Whether the notification is allowed to fire while the device is in low-power idle
        /// (Doze) mode. Defaults to `false`.
        ///
        /// Only used on Android.
        #[serde(default)]
        allow_while_idle: bool,
    },
}

// custom ISO-8601 serialization that does not use 6 digits for years.
mod iso8601 {
    use serde::{Serialize, Serializer, ser::Error as _};
    use time::{
        OffsetDateTime,
        format_description::well_known::Iso8601,
        format_description::well_known::iso8601::{Config, EncodedConfig},
    };

    const SERDE_CONFIG: EncodedConfig = Config::DEFAULT.encode();

    pub fn serialize<S: Serializer>(
        datetime: &OffsetDateTime,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        datetime
            .format(&Iso8601::<SERDE_CONFIG>)
            .map_err(S::Error::custom)?
            .serialize(serializer)
    }
}

/// The payload of a notification, as sent to the platform implementation.
///
/// Build it with [`NotificationBuilder`](crate::NotificationBuilder) rather than constructing it directly.
/// The identifier defaults to a random 32-bit integer when it is not provided.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationData {
    #[serde(default = "default_id")]
    pub id: i32,
    pub channel_id: Option<String>,
    pub title: Option<String>,
    pub body: Option<String>,
    pub schedule: Option<Schedule>,
    pub large_body: Option<String>,
    pub summary: Option<String>,
    pub action_type_id: Option<String>,
    pub group: Option<String>,
    #[serde(default)]
    pub group_summary: bool,
    pub sound: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inbox_lines: Vec<String>,
    pub icon: Option<String>,
    pub large_icon: Option<String>,
    /// Base64-encoded image bytes (PNG/JPEG; optional `data:image/...;base64,`
    /// prefix accepted). When set, takes precedence over `large_icon` (which
    /// is a resource name).
    ///
    /// On Android, used as the MessagingStyle sender avatar (`Person.icon`)
    /// when `conversation_style` is set, and as the regular `setLargeIcon`
    /// otherwise. On iOS 15+, used as the Communication Notification
    /// sender avatar (`INPerson.image`) when `conversation_style` is set
    /// and a `route` / `body` are present; ignored otherwise.
    pub large_icon_bytes: Option<String>,
    /// Drawn as the large icon when neither `large_icon_bytes` nor `large_icon`
    /// is set: Android otherwise gives a `MessagingStyle` sender a blank avatar.
    /// On iOS 15+, drawn as the Communication Notification sender avatar when
    /// `large_icon_bytes` is unset, and never attached as a thumbnail.
    #[serde(default)]
    pub large_icon_letter_tile: Option<LetterTile>,
    pub icon_color: Option<String>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub extra: HashMap<String, serde_json::Value>,
    /// Plugin-managed: the route this notification is associated with.
    /// When set, the iOS willPresent delegate suppresses the foreground banner
    /// if the user is already on this path, and a tap hands it to the app in the
    /// `actionPerformed` payload to navigate to. Optional; unset means "no route".
    #[serde(default)]
    pub route: Option<String>,
    #[serde(default)]
    pub ongoing: bool,
    #[serde(default)]
    pub auto_cancel: bool,
    #[serde(default)]
    pub silent: bool,
    /// Render this notification as part of a conversation thread when set.
    /// On Android this triggers `NotificationCompat.MessagingStyle` (with the
    /// notification's `title` as the sender's display name and `body` as the
    /// message text). On iOS it opts into Communication Notifications, which
    /// requires the
    /// `com.apple.developer.usernotifications.communication` entitlement and
    /// iOS 15+. The consumer must also use a stable `id` per conversation so
    /// successive messages accumulate into the same thread.
    #[serde(default)]
    pub conversation_style: Option<ConversationStyle>,
    /// Set the time that the event occurred (milliseconds since epoch).
    /// Notifications in the panel are sorted by this time.
    /// Android only.
    pub when: Option<i64>,
    /// Show the `when` field as a stopwatch (elapsed time).
    /// Android only.
    #[serde(default)]
    pub uses_chronometer: bool,
    /// Sets the Chronometer to count down instead of counting up.
    /// Only relevant if `uses_chronometer` is true.
    /// Android only.
    #[serde(default)]
    pub chronometer_count_down: bool,
}

/// Per-conversation data needed to render the notification as part of a
/// messaging thread (Android `MessagingStyle` / iOS Communication
/// Notifications). When unset on the parent `NotificationData`, both
/// platforms render the plain "title + body" form instead.
#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConversationStyle {
    /// Stable identifier for the message sender (e.g. an agent/user id),
    /// distinct from the sender's display name. Used as the Android
    /// `Person` key and as the iOS `INPersonHandle.value`, so successive
    /// messages from the same sender — even within the same group thread —
    /// are attributed to one person identity. Falls back to the notification's
    /// `route` when unset, which is correct for direct chats but collapses
    /// different senders in groups. On iOS, a notification without one is not
    /// donated to the system, so a sender the app cannot identify yet is not
    /// learned as a contact.
    #[serde(default)]
    pub sender_id: Option<String>,
    /// When set, marks the notification as a group conversation: on Android
    /// the `MessagingStyle` calls `setConversationTitle(...)` +
    /// `setGroupConversation(true)`, so the collapsed view shows this title
    /// (the group name) and the expanded view stacks each sender's message
    /// with their own display name. On iOS 15+ this is passed as the
    /// `INSendMessageIntent.speakableGroupName`, which surfaces the group name
    /// in Communication Notifications. Leave `None` for direct chats.
    #[serde(default)]
    pub conversation_title: Option<String>,
    /// How many people besides the current user are in the group. iOS only
    /// shows `conversation_title` when it knows a message has recipients, so
    /// it falls back to 1 when this is unset; the real count also feeds the
    /// system's donation data (`INSendMessageIntentDonationMetadata`). Android
    /// has no use for it. Ignored unless `conversation_title` is set.
    #[serde(default)]
    pub recipient_count: Option<u32>,
    /// The conversation's own avatar, as base64-encoded image bytes (optional
    /// `data:image/...;base64,` prefix), alongside the sender's in
    /// `large_icon_bytes`. On Android, the notification's large icon. On iOS 15+,
    /// takes the avatar slot from the sender's. Ignored unless
    /// `conversation_title` is set.
    #[serde(default)]
    pub conversation_icon_bytes: Option<String>,
}

/// Text centred on a coloured square, like the initials avatars of contact
/// lists, drawn with the system fonts so any script or emoji renders.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LetterTile {
    pub text: String,
    /// `#rrggbb`.
    pub background_color: String,
    /// `#rrggbb`.
    pub text_color: String,
}

fn default_id() -> i32 {
    rand::random()
}

impl Default for NotificationData {
    fn default() -> Self {
        Self {
            id: default_id(),
            channel_id: None,
            title: None,
            body: None,
            schedule: None,
            large_body: None,
            summary: None,
            action_type_id: None,
            group: None,
            group_summary: false,
            sound: None,
            inbox_lines: Vec::new(),
            icon: None,
            large_icon: None,
            large_icon_bytes: None,
            large_icon_letter_tile: None,
            icon_color: None,
            attachments: Vec::new(),
            extra: Default::default(),
            route: None,
            ongoing: false,
            auto_cancel: false,
            silent: false,
            conversation_style: None,
            when: None,
            uses_chronometer: false,
            chronometer_count_down: false,
        }
    }
}

/// A notification that was scheduled and has not been delivered yet.
///
/// Returned by `Notification::pending`, which is only available on mobile.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingNotification {
    id: i32,
    title: Option<String>,
    body: Option<String>,
    schedule: Schedule,
}

impl PendingNotification {
    /// The notification identifier.
    pub fn id(&self) -> i32 {
        self.id
    }

    /// The notification title, if it was set.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The notification body, if it was set.
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// The schedule that determines when the notification is delivered.
    pub fn schedule(&self) -> &Schedule {
        &self.schedule
    }
}

/// A notification that was delivered and is still visible in the notification center.
///
/// Returned by `Notification::active`, which is only available on mobile.
/// Which fields are populated depends on the platform, since Android and iOS expose
/// different information about delivered notifications.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveNotification {
    id: i32,
    tag: Option<String>,
    title: Option<String>,
    body: Option<String>,
    group: Option<String>,
    #[serde(default)]
    group_summary: bool,
    #[serde(default)]
    data: HashMap<String, String>,
    #[serde(default)]
    extra: HashMap<String, serde_json::Value>,
    #[serde(default)]
    attachments: Vec<Attachment>,
    action_type_id: Option<String>,
    schedule: Option<Schedule>,
    sound: Option<String>,
}

impl ActiveNotification {
    /// The notification identifier.
    pub fn id(&self) -> i32 {
        self.id
    }

    /// The tag the notification was posted with.
    ///
    /// Only set on Android.
    pub fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }

    /// The notification title, if it was set.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The notification body, if it was set.
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// The identifier of the group the notification belongs to.
    ///
    /// Only set on Android.
    pub fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// Whether the notification is the summary of its group.
    ///
    /// Only set on Android. Defaults to `false`.
    pub fn group_summary(&self) -> bool {
        self.group_summary
    }

    /// The platform extras attached to the notification, as string values.
    ///
    /// Only set on Android, where it holds the `android.app.Notification` extras bundle.
    pub fn data(&self) -> &HashMap<String, String> {
        &self.data
    }

    /// The extra payload that was stored in the notification.
    pub fn extra(&self) -> &HashMap<String, serde_json::Value> {
        &self.extra
    }

    /// The attachments of the notification.
    ///
    /// Only set on iOS.
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// The identifier of the action type the notification was registered with.
    ///
    /// Only set on iOS.
    pub fn action_type_id(&self) -> Option<&str> {
        self.action_type_id.as_deref()
    }

    /// The schedule the notification was delivered with, if it was scheduled.
    pub fn schedule(&self) -> Option<&Schedule> {
        self.schedule.as_ref()
    }

    /// The sound resource name of the notification.
    ///
    /// Only set on iOS.
    pub fn sound(&self) -> Option<&str> {
        self.sound.as_deref()
    }
}

/// A group of [`Action`]s a notification can display, referenced by
/// [`NotificationBuilder::action_type_id`](crate::NotificationBuilder::action_type_id).
///
/// Register it with `Notification::register_action_types` before sending a notification that uses it.
/// It maps to a `UNNotificationCategory` on iOS, to an action group on Android and to the
/// buttons of the notification on desktop.
///
/// Use [`ActionType::builder`] to construct one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionType {
    id: String,
    #[serde(default)]
    actions: Vec<Action>,
    hidden_previews_body_placeholder: Option<String>,
    #[serde(default)]
    custom_dismiss_action: bool,
    #[serde(default)]
    allow_in_car_play: bool,
    #[serde(default)]
    hidden_previews_show_title: bool,
    #[serde(default)]
    hidden_previews_show_subtitle: bool,
}

/// Builder for an [`ActionType`], created with [`ActionType::builder`].
#[derive(Debug)]
pub struct ActionTypeBuilder(ActionType);

impl ActionType {
    /// Creates a builder for an action type with the given identifier.
    ///
    /// All the optional settings default to `false` or [`None`];
    /// call [`ActionTypeBuilder::build`] to get the [`ActionType`].
    pub fn builder(id: impl Into<String>) -> ActionTypeBuilder {
        ActionTypeBuilder(Self {
            id: id.into(),
            actions: Vec::new(),
            hidden_previews_body_placeholder: None,
            custom_dismiss_action: false,
            allow_in_car_play: false,
            hidden_previews_show_title: false,
            hidden_previews_show_subtitle: false,
        })
    }

    /// The identifier of this action type.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The actions associated with this action type.
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    /// The placeholder shown instead of the notification body when previews are hidden.
    ///
    /// Only used on iOS.
    pub fn hidden_previews_body_placeholder(&self) -> Option<&str> {
        self.hidden_previews_body_placeholder.as_deref()
    }

    /// Whether the app is notified when the user dismisses the notification.
    ///
    /// Only used on iOS.
    pub fn custom_dismiss_action(&self) -> bool {
        self.custom_dismiss_action
    }

    /// Whether the notification can be displayed in a CarPlay environment.
    ///
    /// Only used on iOS.
    pub fn allow_in_car_play(&self) -> bool {
        self.allow_in_car_play
    }

    /// Whether the notification title is shown even when previews are hidden.
    ///
    /// Only used on iOS.
    pub fn hidden_previews_show_title(&self) -> bool {
        self.hidden_previews_show_title
    }

    /// Whether the notification subtitle is shown even when previews are hidden.
    ///
    /// Only used on iOS.
    pub fn hidden_previews_show_subtitle(&self) -> bool {
        self.hidden_previews_show_subtitle
    }
}

impl ActionTypeBuilder {
    /// Sets the actions associated with this action type.
    pub fn actions(mut self, actions: Vec<Action>) -> Self {
        self.0.actions = actions;
        self
    }

    /// Sets the placeholder shown instead of the notification body when previews are hidden.
    ///
    /// Only used on iOS.
    pub fn hidden_previews_body_placeholder(
        mut self,
        hidden_previews_body_placeholder: impl Into<String>,
    ) -> Self {
        self.0
            .hidden_previews_body_placeholder
            .replace(hidden_previews_body_placeholder.into());
        self
    }

    /// Sets whether the app is notified when the user dismisses the notification.
    ///
    /// Only used on iOS.
    pub fn custom_dismiss_action(mut self, custom_dismiss_action: bool) -> Self {
        self.0.custom_dismiss_action = custom_dismiss_action;
        self
    }

    /// Sets whether the notification can be displayed in a CarPlay environment.
    ///
    /// Only used on iOS.
    pub fn allow_in_car_play(mut self, allow_in_car_play: bool) -> Self {
        self.0.allow_in_car_play = allow_in_car_play;
        self
    }

    /// Sets whether the notification title is shown even when previews are hidden.
    ///
    /// Only used on iOS.
    pub fn hidden_previews_show_title(mut self, hidden_previews_show_title: bool) -> Self {
        self.0.hidden_previews_show_title = hidden_previews_show_title;
        self
    }

    /// Sets whether the notification subtitle is shown even when previews are hidden.
    ///
    /// Only used on iOS.
    pub fn hidden_previews_show_subtitle(mut self, hidden_previews_show_subtitle: bool) -> Self {
        self.0.hidden_previews_show_subtitle = hidden_previews_show_subtitle;
        self
    }

    /// Builds the [`ActionType`].
    pub fn build(self) -> ActionType {
        self.0
    }
}

/// A button the user can tap on a notification, belonging to an [`ActionType`].
///
/// It maps to a `UNNotificationAction` on iOS. On Android only the identifier, the title
/// and the input flag are used, on desktop only the identifier and the title.
///
/// Use [`Action::builder`] to construct one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    id: String,
    title: String,
    #[serde(default)]
    requires_authentication: bool,
    #[serde(default)]
    foreground: bool,
    #[serde(default)]
    destructive: bool,
    #[serde(default)]
    input: bool,
    input_button_title: Option<String>,
    input_placeholder: Option<String>,
}

/// Builder for an [`Action`], created with [`Action::builder`].
#[derive(Debug)]
pub struct ActionBuilder(Action);

impl Action {
    /// Creates a builder for an action with the given identifier and button title.
    ///
    /// All the optional settings default to `false` or [`None`];
    /// call [`ActionBuilder::build`] to get the [`Action`].
    pub fn builder(id: impl Into<String>, title: impl Into<String>) -> ActionBuilder {
        ActionBuilder(Self {
            id: id.into(),
            title: title.into(),
            requires_authentication: false,
            foreground: false,
            destructive: false,
            input: false,
            input_button_title: None,
            input_placeholder: None,
        })
    }

    /// The identifier of this action, reported back when the user triggers it.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The text displayed on the action button.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Whether the device must be unlocked for the action to run.
    ///
    /// Only used on iOS.
    pub fn requires_authentication(&self) -> bool {
        self.requires_authentication
    }

    /// Whether the app is brought to the foreground when the action is triggered.
    ///
    /// Only used on iOS.
    pub fn foreground(&self) -> bool {
        self.foreground
    }

    /// Whether the action is displayed as destructive, usually in red.
    ///
    /// Only used on iOS.
    pub fn destructive(&self) -> bool {
        self.destructive
    }

    /// Whether triggering the action lets the user type a text response.
    pub fn input(&self) -> bool {
        self.input
    }

    /// The text displayed on the button that submits the text input.
    ///
    /// Only used on iOS.
    pub fn input_button_title(&self) -> Option<&str> {
        self.input_button_title.as_deref()
    }

    /// The placeholder displayed on the empty text input field.
    ///
    /// Only used on iOS.
    pub fn input_placeholder(&self) -> Option<&str> {
        self.input_placeholder.as_deref()
    }
}

impl ActionBuilder {
    /// Sets whether the device must be unlocked for the action to run.
    ///
    /// Only used on iOS.
    pub fn requires_authentication(mut self, requires_authentication: bool) -> Self {
        self.0.requires_authentication = requires_authentication;
        self
    }

    /// Sets whether the app is brought to the foreground when the action is triggered.
    ///
    /// Only used on iOS.
    pub fn foreground(mut self, foreground: bool) -> Self {
        self.0.foreground = foreground;
        self
    }

    /// Sets whether the action is displayed as destructive, usually in red.
    ///
    /// Only used on iOS.
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.0.destructive = destructive;
        self
    }

    /// Sets whether triggering the action lets the user type a text response.
    pub fn input(mut self, input: bool) -> Self {
        self.0.input = input;
        self
    }

    /// Sets the text displayed on the button that submits the text input.
    ///
    /// Only used on iOS.
    pub fn input_button_title(mut self, input_button_title: impl Into<String>) -> Self {
        self.0.input_button_title.replace(input_button_title.into());
        self
    }

    /// Sets the placeholder displayed on the empty text input field.
    ///
    /// Only used on iOS.
    pub fn input_placeholder(mut self, input_placeholder: impl Into<String>) -> Self {
        self.0.input_placeholder.replace(input_placeholder.into());
        self
    }

    /// Builds the [`Action`].
    pub fn build(self) -> Action {
        self.0
    }
}

/// An action the user performed on a notification, delivered to the handlers of
/// `Notification::on_action` and to the `onAction` listeners of the JavaScript API.
///
/// On desktop it is emitted when the user clicks the notification body (`actionId` = `tap`) or
/// one of the actions of its [`ActionType`], as far as the notification server reports it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionPerformed {
    action_id: String,
    input_value: Option<String>,
    /// Read leniently: the platforms describe the notification differently, and an action is
    /// still worth reporting when its notification cannot be read.
    #[serde(default, deserialize_with = "lenient_notification")]
    notification: Option<ActiveNotification>,
}

fn lenient_notification<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<ActiveNotification>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

impl ActionPerformed {
    /// The identifier of the performed action: `tap` for a click on the notification itself,
    /// `dismiss` for a dismissal reported on iOS, otherwise the identifier of the [`Action`].
    pub fn action_id(&self) -> &str {
        &self.action_id
    }

    /// The text the user typed, for an [`Action`] with an input field (mobile only).
    pub fn input_value(&self) -> Option<&str> {
        self.input_value.as_deref()
    }

    /// The notification the action was performed on, as far as the platform reports it.
    pub fn notification(&self) -> Option<&ActiveNotification> {
        self.notification.as_ref()
    }
}

#[cfg(target_os = "android")]
pub use android::*;

#[cfg(target_os = "android")]
mod android {
    use serde::{Deserialize, Serialize};
    use serde_repr::{Deserialize_repr, Serialize_repr};

    /// How much the notifications of a [`Channel`] interrupt the user.
    ///
    /// It maps to the `NotificationManager.IMPORTANCE_*` constants and is serialized as its
    /// integer value. Only available on Android.
    #[derive(Debug, Default, Clone, Copy, Serialize_repr, Deserialize_repr)]
    #[repr(u8)]
    pub enum Importance {
        /// The notifications are not shown.
        None = 0,
        /// The notifications are only shown in the shade, below the fold, without a status bar icon.
        Min = 1,
        /// The notifications are shown without a sound.
        Low = 2,
        /// The notifications are shown and make a sound.
        ///
        /// This is the value used when the channel does not define an importance.
        #[default]
        Default = 3,
        /// The notifications are shown, make a sound and pop up as a heads-up notification.
        High = 4,
    }

    /// How much of a notification is shown on the lock screen.
    ///
    /// It maps to the `Notification.VISIBILITY_*` constants and is serialized as its
    /// integer value. Only available on Android.
    #[derive(Debug, Clone, Copy, Serialize_repr, Deserialize_repr)]
    #[repr(i8)]
    pub enum Visibility {
        /// The notification is not shown on the lock screen at all.
        Secret = -1,
        /// The notification is shown on the lock screen with its sensitive content hidden.
        ///
        /// This is the value used when the channel does not define a visibility.
        Private = 0,
        /// The notification is shown in full on the lock screen.
        Public = 1,
    }

    /// A notification channel, the category users configure notification behavior on.
    ///
    /// Notifications reference a channel through
    /// [`NotificationBuilder::channel_id`](crate::NotificationBuilder::channel_id) and are not
    /// delivered when the channel does not exist. Only available on Android.
    /// Use [`Channel::builder`] to construct one.
    #[derive(Debug, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Channel {
        id: String,
        name: String,
        description: Option<String>,
        sound: Option<String>,
        lights: bool,
        light_color: Option<String>,
        vibration: bool,
        importance: Importance,
        visibility: Option<Visibility>,
    }

    /// Builder for a [`Channel`], created with [`Channel::builder`].
    ///
    /// Only available on Android.
    #[derive(Debug)]
    pub struct ChannelBuilder(Channel);

    impl Channel {
        /// Creates a builder for a channel with the given identifier and user visible name.
        ///
        /// Lights and vibration are disabled, the importance defaults to [`Importance::Default`]
        /// and the remaining settings default to [`None`];
        /// call [`ChannelBuilder::build`] to get the [`Channel`].
        pub fn builder(id: impl Into<String>, name: impl Into<String>) -> ChannelBuilder {
            ChannelBuilder(Self {
                id: id.into(),
                name: name.into(),
                description: None,
                sound: None,
                lights: false,
                light_color: None,
                vibration: false,
                importance: Default::default(),
                visibility: None,
            })
        }

        /// The identifier of this channel.
        pub fn id(&self) -> &str {
            &self.id
        }

        /// The user visible name of this channel.
        pub fn name(&self) -> &str {
            &self.name
        }

        /// The user visible description of this channel.
        pub fn description(&self) -> Option<&str> {
            self.description.as_deref()
        }

        /// The name of the sound resource played by the notifications of this channel.
        ///
        /// The resource must be placed in the app's `res/raw` folder.
        pub fn sound(&self) -> Option<&str> {
            self.sound.as_deref()
        }

        /// Whether the notifications of this channel blink the device light.
        pub fn lights(&self) -> bool {
            self.lights
        }

        /// The color of the device light, as a color string such as `#ff0000`.
        pub fn light_color(&self) -> Option<&str> {
            self.light_color.as_deref()
        }

        /// Whether the notifications of this channel vibrate the device.
        pub fn vibration(&self) -> bool {
            self.vibration
        }

        /// How much the notifications of this channel interrupt the user.
        pub fn importance(&self) -> Importance {
            self.importance
        }

        /// How much of the notifications of this channel is shown on the lock screen.
        ///
        /// [`Visibility::Private`] is used when this is [`None`].
        pub fn visibility(&self) -> Option<Visibility> {
            self.visibility
        }
    }

    impl ChannelBuilder {
        /// Sets the user visible description of the channel.
        pub fn description(mut self, description: impl Into<String>) -> Self {
            self.0.description.replace(description.into());
            self
        }

        /// Sets the name of the sound resource played by the notifications of this channel.
        ///
        /// The resource must be placed in the app's `res/raw` folder.
        pub fn sound(mut self, sound: impl Into<String>) -> Self {
            self.0.sound.replace(sound.into());
            self
        }

        /// Sets whether the notifications of this channel blink the device light.
        pub fn lights(mut self, lights: bool) -> Self {
            self.0.lights = lights;
            self
        }

        /// Sets the color of the device light, as a color string such as `#ff0000`.
        pub fn light_color(mut self, color: impl Into<String>) -> Self {
            self.0.light_color.replace(color.into());
            self
        }

        /// Sets whether the notifications of this channel vibrate the device.
        pub fn vibration(mut self, vibration: bool) -> Self {
            self.0.vibration = vibration;
            self
        }

        /// Sets how much the notifications of this channel interrupt the user.
        pub fn importance(mut self, importance: Importance) -> Self {
            self.0.importance = importance;
            self
        }

        /// Sets how much of the notifications of this channel is shown on the lock screen.
        pub fn visibility(mut self, visibility: Visibility) -> Self {
            self.0.visibility.replace(visibility);
            self
        }

        /// Builds the [`Channel`].
        pub fn build(self) -> Channel {
            self.0
        }
    }
}
