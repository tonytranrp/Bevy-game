//! `Cinematic` (STUB, Phase 3): a keyframed camera track for big events (dam repair, powering a site)
//! and, later, the front end. Keys hold poses; each segment eases with the same `Ease` curves as the
//! front-end timeline (`sdk/animation/timeline.rs`). Pure maths, tested; `CinematicRequested` is refused
//! until Phase 3.

use crate::sdk::animation::timeline::Ease;
use crate::sdk::camera::pose::{CameraPose, blend_poses};

/// One key: the pose reached at `at_s`, through `ease`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinematicKey {
    pub at_s: f32,
    pub pose: CameraPose,
    pub ease: Ease,
}

/// Why a track is unusable.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
pub enum TrackError {
    #[error("a cinematic track needs at least one key")]
    Empty,
    #[error("key {0}: times must be finite and strictly increasing")]
    Order(usize),
}

/// Keys sorted by time (validated).
#[derive(Debug, Clone, PartialEq)]
pub struct CinematicTrack {
    keys: Vec<CinematicKey>,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
impl CinematicTrack {
    /// Validates the keys (non-empty, finite strictly increasing times).
    pub fn new(keys: Vec<CinematicKey>) -> Result<Self, TrackError> {
        if keys.is_empty() {
            return Err(TrackError::Empty);
        }
        let mut last = f32::NEG_INFINITY;
        for (index, key) in keys.iter().enumerate() {
            if !key.at_s.is_finite() || key.at_s <= last {
                return Err(TrackError::Order(index));
            }
            last = key.at_s;
        }
        Ok(Self { keys })
    }

    /// One pose held forever.
    pub fn hold(pose: CameraPose) -> Self {
        Self { keys: vec![CinematicKey { at_s: 0.0, pose, ease: Ease::Linear }] }
    }

    /// Time of the last key.
    pub fn duration_s(&self) -> f32 {
        self.keys.last().map_or(0.0, |key| key.at_s)
    }

    /// Pure: the pose at `time_s` (before the first key: the first pose; after the last: the last).
    pub fn sample(&self, time_s: f32) -> CameraPose {
        let Some(first) = self.keys.first() else { return CameraPose::default() };
        if time_s <= first.at_s {
            return first.pose;
        }
        for pair in self.keys.windows(2) {
            let [a, b] = pair else { continue };
            if time_s <= b.at_s {
                let t = (time_s - a.at_s) / (b.at_s - a.at_s);
                return blend_poses(&a.pose, &b.pose, t, b.ease);
            }
        }
        self.keys.last().map_or(first.pose, |key| key.pose)
    }
}

/// A track being played.
#[derive(Debug, Clone, PartialEq)]
pub struct CinematicPlayback {
    pub track: CinematicTrack,
    pub time_s: f32,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
impl CinematicPlayback {
    pub fn new(track: CinematicTrack) -> Self {
        Self { track, time_s: 0.0 }
    }

    /// Advances by `dt` and returns the pose.
    pub fn advance(&mut self, dt: f32) -> CameraPose {
        self.time_s += dt.max(0.0);
        self.track.sample(self.time_s)
    }

    /// True once past the last key (`CinematicFinished` later).
    pub fn finished(&self) -> bool {
        self.time_s >= self.track.duration_s()
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::{Vec3, default};

    use super::*;

    fn key(at_s: f32, x: f32) -> CinematicKey {
        CinematicKey { at_s, pose: CameraPose { position: Vec3::new(x, 0.0, 0.0), ..default() }, ease: Ease::Linear }
    }

    #[test]
    fn validation() {
        assert_eq!(CinematicTrack::new(vec![]), Err(TrackError::Empty));
        assert_eq!(CinematicTrack::new(vec![key(0.0, 0.0), key(0.0, 1.0)]), Err(TrackError::Order(1)));
        assert_eq!(CinematicTrack::new(vec![key(f32::NAN, 0.0)]), Err(TrackError::Order(0)));
    }

    #[test]
    fn samples_between_keys_and_holds_at_the_ends() {
        let track = CinematicTrack::new(vec![key(1.0, 0.0), key(3.0, 10.0), key(4.0, 20.0)]).expect("valid");
        assert!((track.sample(0.0).position.x).abs() < 1e-6);
        assert!((track.sample(2.0).position.x - 5.0).abs() < 1e-5);
        assert!((track.sample(3.5).position.x - 15.0).abs() < 1e-5);
        assert!((track.sample(9.0).position.x - 20.0).abs() < 1e-6);
        let mut playback = CinematicPlayback::new(track);
        playback.advance(2.0);
        assert!(!playback.finished());
        playback.advance(2.0);
        assert!(playback.finished());
    }
}
