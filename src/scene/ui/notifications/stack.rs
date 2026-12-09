//! The toast stack as pure data: a queue of waiting notifications and the visible ones, with
//! their age. No ECS: `mod.rs` feeds it messages and time and mirrors it into UI nodes.

use std::collections::VecDeque;

use crate::sdk::assets::ui_tuning::{NotificationTuning, OverflowPolicy};

/// One notification.
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    /// Increasing id (newest = largest); the UI node of a toast carries it.
    pub id: u64,
    /// Text as shown (printable ASCII, trimmed).
    pub text: String,
    /// How long it stays (seconds, clamped to the tuning's range).
    pub duration_secs: f32,
    /// Seconds since it became visible (0 while waiting).
    pub age_secs: f32,
}

impl Toast {
    /// Opacity 0..=1: fades in over `fade_in`, out over the last `fade_out` seconds.
    pub fn alpha(&self, fade_in_secs: f32, fade_out_secs: f32) -> f32 {
        let fade_in = if fade_in_secs > 0.0 { self.age_secs / fade_in_secs } else { 1.0 };
        let left = self.duration_secs - self.age_secs;
        let fade_out = if fade_out_secs > 0.0 { left / fade_out_secs } else { 1.0 };
        fade_in.min(fade_out).clamp(0.0, 1.0)
    }

    fn expired(&self) -> bool {
        self.age_secs >= self.duration_secs
    }
}

/// Why a notification was not queued.
#[derive(Debug, Clone, PartialEq)]
pub enum Rejected {
    /// Empty (or only whitespace / unprintable) text.
    EmptyText,
    /// The waiting queue was full and the policy drops new ones.
    QueueFull,
}

/// Waiting and visible toasts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToastStack {
    /// Visible toasts, oldest first (the UI shows the newest on top).
    pub visible: Vec<Toast>,
    /// Waiting toasts, oldest first.
    pub waiting: VecDeque<Toast>,
    next_id: u64,
}

/// Text for the default UI font: printable ASCII, whitespace runs collapsed, other characters
/// replaced by `?`.
pub fn clean_text(text: &str) -> String {
    let replaced: String =
        text.chars().map(|c| if c.is_ascii_graphic() || c.is_whitespace() { c } else { '?' }).collect();
    replaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl ToastStack {
    /// Queues a notification. Returns the id, or why it was not queued. When the queue is full
    /// and the policy is `DropOldest`, the oldest waiting toast makes room (returned as `Ok`).
    pub fn push(&mut self, text: &str, seconds: f32, tuning: &NotificationTuning) -> Result<u64, Rejected> {
        let text = clean_text(text);
        if text.is_empty() {
            return Err(Rejected::EmptyText);
        }
        if self.waiting.len() >= tuning.queue_capacity {
            match tuning.overflow {
                OverflowPolicy::DropNewest => return Err(Rejected::QueueFull),
                OverflowPolicy::DropOldest => {
                    self.waiting.pop_front();
                }
            }
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let duration_secs = if seconds.is_finite() {
            seconds.clamp(tuning.min_seconds, tuning.max_seconds)
        } else {
            tuning.min_seconds
        };
        self.waiting.push_back(Toast { id, text, duration_secs, age_secs: 0.0 });
        Ok(id)
    }

    /// Ages the visible toasts by `dt_secs`, drops the expired ones and shows waiting ones while
    /// there is room. Returns true when the visible list changed (added or removed).
    pub fn advance(&mut self, dt_secs: f32, tuning: &NotificationTuning) -> bool {
        let dt = if dt_secs.is_finite() { dt_secs.max(0.0) } else { 0.0 };
        for toast in &mut self.visible {
            toast.age_secs += dt;
        }
        let before = self.visible.len();
        self.visible.retain(|toast| !toast.expired());
        let mut changed = self.visible.len() != before;
        while self.visible.len() < tuning.max_visible {
            let Some(next) = self.waiting.pop_front() else { break };
            self.visible.push(next);
            changed = true;
        }
        changed
    }

    /// Hides every visible toast (their screen is gone); waiting ones stay queued.
    pub fn clear_visible(&mut self) {
        self.visible.clear();
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::utils::testing::assert_exact_eq;

    fn tuning() -> NotificationTuning {
        NotificationTuning {
            max_visible: 2,
            queue_capacity: 3,
            min_seconds: 1.0,
            max_seconds: 8.0,
            fade_in_secs: 0.25,
            fade_out_secs: 0.5,
            overflow: OverflowPolicy::DropOldest,
            font_px: 16.0,
            width_px: 360.0,
            padding_x_px: 14.0,
            padding_y_px: 10.0,
            border_px: 1.0,
            radius_px: 8.0,
            gap_px: 8.0,
            top_px: 24.0,
            right_px: 24.0,
        }
    }

    #[test]
    fn push_cleans_text_and_clamps_duration() {
        let mut stack = ToastStack::default();
        let t = tuning();
        stack.push("  Region   locked\n", 0.1, &t).expect("queued");
        stack.push("Caf\u{e9} saved", 99.0, &t).expect("queued");
        stack.push("nan", f32::NAN, &t).expect("queued");
        let waiting: Vec<(&str, f32)> =
            stack.waiting.iter().map(|toast| (toast.text.as_str(), toast.duration_secs)).collect();
        assert_eq!(waiting, [("Region locked", 1.0), ("Caf? saved", 8.0), ("nan", 1.0)]);
        assert_eq!(stack.push(" \t ", 2.0, &t), Err(Rejected::EmptyText));
    }

    #[test]
    fn advance_shows_at_most_max_visible_and_expires_on_time() {
        let mut stack = ToastStack::default();
        let t = tuning();
        for text in ["a", "b", "c"] {
            stack.push(text, 2.0, &t).expect("queued");
        }
        assert!(stack.advance(0.0, &t));
        assert_eq!(stack.visible.iter().map(|toast| toast.text.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(stack.waiting.len(), 1);
        assert!(!stack.advance(1.9, &t), "nothing expires before 2 s");
        assert!(stack.advance(0.1, &t), "both expire at 2 s; c shows");
        assert_eq!(stack.visible.iter().map(|toast| toast.text.as_str()).collect::<Vec<_>>(), ["c"]);
        assert_exact_eq!(stack.visible[0].age_secs, 0.0);
        stack.advance(2.0, &t);
        assert!(stack.visible.is_empty() && stack.waiting.is_empty());
    }

    #[test]
    fn overflow_policies() {
        let mut t = tuning();
        let mut stack = ToastStack::default();
        for text in ["1", "2", "3", "4"] {
            stack.push(text, 2.0, &t).expect("drop-oldest always queues");
        }
        assert_eq!(stack.waiting.iter().map(|toast| toast.text.as_str()).collect::<Vec<_>>(), ["2", "3", "4"]);

        t.overflow = OverflowPolicy::DropNewest;
        assert_eq!(stack.push("5", 2.0, &t), Err(Rejected::QueueFull));
        assert_eq!(stack.waiting.len(), 3);
    }

    #[test]
    fn alpha_fades_in_and_out() {
        let toast = |age_secs| Toast { id: 0, text: "x".into(), duration_secs: 2.0, age_secs };
        assert_exact_eq!(toast(0.0).alpha(0.25, 0.5), 0.0);
        assert!((toast(0.125).alpha(0.25, 0.5) - 0.5).abs() < 1e-6);
        assert_exact_eq!(toast(1.0).alpha(0.25, 0.5), 1.0);
        assert!((toast(1.75).alpha(0.25, 0.5) - 0.5).abs() < 1e-6);
        assert_exact_eq!(toast(2.0).alpha(0.25, 0.5), 0.0);
        assert_exact_eq!(toast(1.0).alpha(0.0, 0.0), 1.0, "no fades");
    }

    #[test]
    fn clear_visible_keeps_the_queue() {
        let mut stack = ToastStack::default();
        let t = tuning();
        for text in ["a", "b", "c"] {
            stack.push(text, 2.0, &t).expect("queued");
        }
        stack.advance(0.0, &t);
        stack.clear_visible();
        assert!(stack.visible.is_empty());
        assert_eq!(stack.waiting.len(), 1);
    }

    proptest! {
        #[test]
        fn never_more_visible_than_allowed_and_alpha_in_range(
            pushes in prop::collection::vec((0.0f32..20.0, 0.0f32..3.0), 0..40),
            max_visible in 1usize..5,
        ) {
            let mut t = tuning();
            t.max_visible = max_visible;
            let mut stack = ToastStack::default();
            for (seconds, dt) in pushes {
                let _ = stack.push("note", seconds, &t);
                stack.advance(dt, &t);
                prop_assert!(stack.visible.len() <= max_visible);
                prop_assert!(stack.waiting.len() <= t.queue_capacity);
                for toast in &stack.visible {
                    let alpha = toast.alpha(t.fade_in_secs, t.fade_out_secs);
                    prop_assert!((0.0..=1.0).contains(&alpha));
                    prop_assert!(toast.duration_secs >= t.min_seconds && toast.duration_secs <= t.max_seconds);
                }
                prop_assert!(stack.visible.windows(2).all(|pair| pair[0].id < pair[1].id), "visible stays oldest first");
            }
        }
    }
}
