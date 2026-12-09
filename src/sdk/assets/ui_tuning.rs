//! UI tuning from `assets/config/ui.ron` ([`UiTuning`]): text sizes of the pause menu and the
//! HUD, and the notification stack (`scene/ui`). Embedded at compile time and validated by the
//! shared loader ([`super::embedded`]); an invalid file inserts [`UiTuningError`] and
//! [`UiTuning::fallback`]. Colours stay in `scene/ui/theme.rs` (style constants, not tuning).

use bevy::prelude::*;
use serde::Deserialize;

use super::embedded::{EmbeddedConfig, install_config, parse_ron};

const UI_RON: &str = include_str!("../../../assets/config/ui.ron");

/// Schema version this build reads.
const VERSION: u32 = 1;

/// Text sizes, in px.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TextTuning {
    pub pause_title: f32,
    pub pause_button: f32,
    pub pause_hint: f32,
    pub hud_hint: f32,
    pub hud_status: f32,
}

/// What happens to a new notification when the waiting queue is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum OverflowPolicy {
    /// The oldest waiting notification is dropped to make room.
    DropOldest,
    /// The new notification is dropped.
    DropNewest,
}

/// The notification stack ("toasts").
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NotificationTuning {
    /// Visible at once (1..=8).
    pub max_visible: usize,
    /// Waiting notifications kept (1..=64).
    pub queue_capacity: usize,
    pub overflow: OverflowPolicy,
    /// Display time range (seconds) a notification's `seconds` is clamped to.
    pub min_seconds: f32,
    pub max_seconds: f32,
    pub fade_in_secs: f32,
    pub fade_out_secs: f32,
    pub font_px: f32,
    pub width_px: f32,
    /// Padding inside a toast (px).
    pub padding_x_px: f32,
    pub padding_y_px: f32,
    /// Outline width and corner radius of a toast (px).
    pub border_px: f32,
    pub radius_px: f32,
    pub gap_px: f32,
    pub top_px: f32,
    pub right_px: f32,
}

/// All UI tuning (one file).
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct UiTuning {
    /// Schema version (1).
    pub version: u32,
    pub text: TextTuning,
    pub notifications: NotificationTuning,
}

/// Why the UI tuning was rejected.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum UiTuningErrorKind {
    /// The RON text does not match the schema.
    #[error("cannot parse ui tuning: {0}")]
    Parse(String),
    /// Only version 1 exists.
    #[error("unsupported ui tuning version {0}")]
    Version(u32),
    /// A number is out of its range.
    #[error("invalid value in ui tuning: {0}")]
    BadValue(String),
}

/// Present (next to the fallback) when the embedded file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct UiTuningError(
    #[expect(dead_code, reason = "read by the planned debug overlay; the loader logs it")] pub UiTuningErrorKind,
);

fn bad(what: &str) -> UiTuningErrorKind {
    UiTuningErrorKind::BadValue(what.to_owned())
}

/// A text size: finite and in 4..=200 px.
fn text_px(value: f32) -> bool {
    value.is_finite() && (4.0..=200.0).contains(&value)
}

/// Finite and not negative.
fn non_negative(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}

impl UiTuning {
    /// Every rule. Pure.
    pub fn validate(&self) -> Result<(), UiTuningErrorKind> {
        if self.version != VERSION {
            return Err(UiTuningErrorKind::Version(self.version));
        }
        let t = &self.text;
        if ![t.pause_title, t.pause_button, t.pause_hint, t.hud_hint, t.hud_status].into_iter().all(text_px) {
            return Err(bad("text sizes must be 4..=200 px"));
        }
        let n = &self.notifications;
        if !(1..=8).contains(&n.max_visible) {
            return Err(bad("notifications.max_visible must be 1..=8"));
        }
        if !(1..=64).contains(&n.queue_capacity) {
            return Err(bad("notifications.queue_capacity must be 1..=64"));
        }
        if !(n.min_seconds.is_finite()
            && n.min_seconds > 0.0
            && n.max_seconds.is_finite()
            && n.max_seconds >= n.min_seconds)
        {
            return Err(bad("notifications: 0 < min_seconds <= max_seconds"));
        }
        if !(non_negative(n.fade_in_secs)
            && non_negative(n.fade_out_secs)
            && n.fade_in_secs + n.fade_out_secs <= n.min_seconds)
        {
            return Err(bad("notifications: fades must be >= 0 and fit in min_seconds"));
        }
        if !text_px(n.font_px) {
            return Err(bad("notifications.font_px must be 4..=200"));
        }
        let spacing = [n.gap_px, n.top_px, n.right_px, n.padding_x_px, n.padding_y_px, n.border_px, n.radius_px];
        if !(n.width_px.is_finite() && n.width_px > 0.0 && spacing.into_iter().all(non_negative)) {
            return Err(bad("notifications: width positive; gap, margins, padding, border, radius >= 0"));
        }
        Ok(())
    }

    /// Safe tuning used when the file is invalid. Passes [`Self::validate`].
    pub fn fallback() -> Self {
        Self {
            version: VERSION,
            text: TextTuning {
                pause_title: 56.0,
                pause_button: 22.0,
                pause_hint: 14.0,
                hud_hint: 14.0,
                hud_status: 14.0,
            },
            notifications: NotificationTuning {
                max_visible: 3,
                queue_capacity: 8,
                overflow: OverflowPolicy::DropOldest,
                min_seconds: 1.5,
                max_seconds: 10.0,
                fade_in_secs: 0.2,
                fade_out_secs: 0.4,
                font_px: 16.0,
                width_px: 380.0,
                padding_x_px: 14.0,
                padding_y_px: 10.0,
                border_px: 1.0,
                radius_px: 8.0,
                gap_px: 8.0,
                top_px: 24.0,
                right_px: 24.0,
            },
        }
    }
}

impl EmbeddedConfig for UiTuning {
    const CONFIG_NAME: &'static str = "ui tuning";
    type Error = UiTuningErrorKind;
    type ErrorResource = UiTuningError;

    fn config_text() -> &'static str {
        UI_RON
    }

    fn parse_config(text: &str) -> Result<Self, UiTuningErrorKind> {
        let tuning: Self = parse_ron(text).map_err(UiTuningErrorKind::Parse)?;
        tuning.validate()?;
        Ok(tuning)
    }

    fn config_fallback() -> Option<Self> {
        Some(Self::fallback())
    }

    fn error_resource(error: UiTuningErrorKind) -> UiTuningError {
        UiTuningError(error)
    }
}

/// Inserts [`UiTuning`] (valid file or fallback) and, on error, [`UiTuningError`].
pub fn plugin(app: &mut App) {
    install_config::<UiTuning>(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };

    #[test]
    fn embedded_file_and_fallback_are_valid() {
        let tuning = assert_embedded_is_valid::<UiTuning>();
        assert_eq!(tuning, UiTuning::fallback(), "the fallback mirrors the shipped file");
        assert_eq!(UiTuning::fallback().validate(), Ok(()));
    }

    #[test]
    fn broken_text_gives_error_and_fallback() {
        let message = assert_broken_text_installs_error_and_fallback::<UiTuning>();
        assert!(message.starts_with("cannot parse ui tuning"), "{message}");
    }

    #[test]
    fn out_of_range_values_are_rejected_with_a_reason() {
        let cases: Vec<(&str, fn(&mut UiTuning))> = vec![
            ("text sizes", |t| t.text.pause_title = 0.0),
            ("text sizes", |t| t.text.hud_status = f32::NAN),
            ("max_visible", |t| t.notifications.max_visible = 0),
            ("queue_capacity", |t| t.notifications.queue_capacity = 65),
            ("min_seconds", |t| t.notifications.max_seconds = 1.0),
            ("min_seconds", |t| t.notifications.min_seconds = 0.0),
            ("fades", |t| t.notifications.fade_in_secs = -1.0),
            ("fades", |t| t.notifications.fade_out_secs = 5.0),
            ("font_px", |t| t.notifications.font_px = 1000.0),
            ("width", |t| t.notifications.width_px = 0.0),
            ("width", |t| t.notifications.gap_px = -1.0),
            ("padding", |t| t.notifications.radius_px = f32::NAN),
        ];
        for (reason, case) in cases {
            let mut tuning = UiTuning::fallback();
            case(&mut tuning);
            match tuning.validate() {
                Err(UiTuningErrorKind::BadValue(text)) => {
                    assert!(text.contains(reason), "{text:?} should mention {reason:?}");
                }
                other => panic!("{reason}: expected BadValue, got {other:?}"),
            }
        }
        let mut tuning = UiTuning::fallback();
        tuning.version = 2;
        assert_eq!(tuning.validate(), Err(UiTuningErrorKind::Version(2)));
    }
}
