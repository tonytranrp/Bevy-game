//! Eased keyframe tracks: the data form of an animation curve (pure, no ECS).
//!
//! A track is a list of keys `(at, value, ease)`; `ease` shapes the segment that *ends* at the key.
//! Before the first key the track holds the first value, after the last key the last value.
//! [`EasedTrack`] wraps the keys as a `Curve<f32>` so an `AnimatableCurve` can play it exactly
//! (no baking to linear samples).

use bevy::curve::{Curve, EaseFunction, Interval};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Shape of one segment. Data form of the common `EaseFunction`s, plus `Step`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize, Reflect)]
pub enum Ease {
    /// Straight line.
    #[default]
    Linear,
    /// Holds the previous value, jumps to this key's value exactly at its time.
    Step,
    SineIn,
    SineOut,
    SineInOut,
    QuadIn,
    QuadOut,
    QuadInOut,
    CubicIn,
    CubicOut,
    CubicInOut,
    QuarticOut,
    ExpoOut,
    BackOut,
}

impl Ease {
    /// Eased progress for a linear progress `x` (clamped to 0..=1).
    pub fn apply(self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        let function = match self {
            Self::Linear => return x,
            Self::Step => return if x >= 1.0 { 1.0 } else { 0.0 },
            Self::SineIn => EaseFunction::SineIn,
            Self::SineOut => EaseFunction::SineOut,
            Self::SineInOut => EaseFunction::SineInOut,
            Self::QuadIn => EaseFunction::QuadraticIn,
            Self::QuadOut => EaseFunction::QuadraticOut,
            Self::QuadInOut => EaseFunction::QuadraticInOut,
            Self::CubicIn => EaseFunction::CubicIn,
            Self::CubicOut => EaseFunction::CubicOut,
            Self::CubicInOut => EaseFunction::CubicInOut,
            Self::QuarticOut => EaseFunction::QuarticOut,
            Self::ExpoOut => EaseFunction::ExponentialOut,
            Self::BackOut => EaseFunction::BackOut,
        };
        function.sample_clamped(x)
    }
}

/// One key of a track: the value reached at `at` seconds, through `ease`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Reflect)]
pub struct TrackKey {
    /// Seconds from the start of the timeline.
    pub at: f32,
    /// Value at `at`.
    pub value: f32,
    /// Shape of the segment from the previous key to this one.
    #[serde(default)]
    pub ease: Ease,
}

impl TrackKey {
    /// A key with the default (linear) ease.
    pub fn new(at: f32, value: f32, ease: Ease) -> Self {
        Self { at, value, ease }
    }
}

/// Value of `keys` at time `t`. Keys must be sorted by time (validated by the caller);
/// an empty list samples as 0.
pub fn sample_keys(keys: &[TrackKey], t: f32) -> f32 {
    let Some(first) = keys.first() else {
        return 0.0;
    };
    if t <= first.at {
        return first.value;
    }
    for pair in keys.windows(2) {
        let [from, to] = pair else { continue };
        if t <= to.at {
            let span = to.at - from.at;
            let x = if span > 0.0 { (t - from.at) / span } else { 1.0 };
            return from.value + (to.value - from.value) * to.ease.apply(x);
        }
    }
    keys.last().map_or(first.value, |last| last.value)
}

/// Keys as a `Curve<f32>` over `[first.at, last.at]` (everywhere for a single key).
/// Used inside an `AnimatableCurve`, so it derives `Reflect`.
#[derive(Debug, Clone, Reflect)]
pub struct EasedTrack {
    keys: Vec<TrackKey>,
}

impl EasedTrack {
    /// `None` for an empty list. The keys must be sorted by time (validated upstream).
    pub fn new(keys: Vec<TrackKey>) -> Option<Self> {
        (!keys.is_empty()).then_some(Self { keys })
    }
}

impl Curve<f32> for EasedTrack {
    fn domain(&self) -> Interval {
        match (self.keys.first(), self.keys.last()) {
            (Some(first), Some(last)) => Interval::new(first.at, last.at).unwrap_or(Interval::EVERYWHERE),
            _ => Interval::EVERYWHERE,
        }
    }

    fn sample_unchecked(&self, t: f32) -> f32 {
        sample_keys(&self.keys, t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    fn keys() -> Vec<TrackKey> {
        vec![
            TrackKey::new(0.5, 0.0, Ease::Linear),
            TrackKey::new(1.5, 1.0, Ease::Linear),
            TrackKey::new(2.0, 0.0, Ease::CubicInOut),
            TrackKey::new(3.0, 4.0, Ease::Step),
        ]
    }

    #[test]
    fn sample_holds_ends_and_interpolates() {
        let keys = keys();
        assert_exact_eq!(sample_keys(&keys, -1.0), 0.0, "before the first key: first value");
        assert_exact_eq!(sample_keys(&keys, 0.5), 0.0);
        assert!((sample_keys(&keys, 1.0) - 0.5).abs() < 1e-6, "linear midpoint");
        assert_exact_eq!(sample_keys(&keys, 1.5), 1.0, "exact key");
        assert!((sample_keys(&keys, 1.75) - 0.5).abs() < 1e-6, "cubic in-out is symmetric");
        assert!(sample_keys(&keys, 1.6) > 0.95, "cubic in-out starts slowly");
        assert_exact_eq!(sample_keys(&keys, 2.9), 0.0, "step holds the previous value");
        assert_exact_eq!(sample_keys(&keys, 3.0), 4.0, "step jumps at its key");
        assert_exact_eq!(sample_keys(&keys, 10.0), 4.0, "after the last key: last value");
        assert_exact_eq!(sample_keys(&[], 1.0), 0.0);
    }

    #[test]
    fn eases_map_zero_to_zero_and_one_to_one() {
        for ease in [
            Ease::Linear,
            Ease::Step,
            Ease::SineIn,
            Ease::SineOut,
            Ease::SineInOut,
            Ease::QuadIn,
            Ease::QuadOut,
            Ease::QuadInOut,
            Ease::CubicIn,
            Ease::CubicOut,
            Ease::CubicInOut,
            Ease::QuarticOut,
            Ease::ExpoOut,
            Ease::BackOut,
        ] {
            assert!(ease.apply(0.0).abs() < 1e-4, "{ease:?}(0)");
            assert!((ease.apply(1.0) - 1.0).abs() < 1e-4, "{ease:?}(1)");
            assert!(ease.apply(-3.0).abs() < 1e-4, "{ease:?} clamps below");
        }
        assert!(Ease::CubicOut.apply(0.5) > 0.5 && Ease::CubicIn.apply(0.5) < 0.5);
    }

    #[test]
    fn eased_track_is_a_curve_over_its_keys() {
        let track = EasedTrack::new(keys()).expect("non-empty");
        assert_eq!(track.domain(), Interval::new(0.5, 3.0).expect("interval"));
        assert_exact_eq!(track.sample_clamped(99.0), 4.0);
        assert_exact_eq!(track.sample_clamped(-99.0), 0.0);
        let single = EasedTrack::new(vec![TrackKey::new(1.0, 0.25, Ease::Linear)]).expect("one key");
        assert_eq!(single.domain(), Interval::EVERYWHERE);
        assert_exact_eq!(single.sample_clamped(5.0), 0.25);
        assert!(EasedTrack::new(Vec::new()).is_none());
    }
}
