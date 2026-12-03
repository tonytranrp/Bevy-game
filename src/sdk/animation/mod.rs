//! Animation helpers over Bevy's animation graph.
//!
//! - `timeline.rs`: eased keyframe tracks (`Ease`, `TrackKey`, `EasedTrack`, a `Curve<f32>`), pure.
//! - `channel.rs`: `DriverField` + `FieldChannel`, a custom `AnimatableProperty` that lets an
//!   `AnimationClip` animate one `f32` field of a "driver" component (presentation systems then map
//!   the driver to UI, camera or materials, which are not directly animatable).
//!
//! Nothing to register: `AnimationPlugin` comes with `DefaultPlugins`.

pub mod channel;
pub mod timeline;

pub use channel::{DriverField, add_driver_track};
pub use timeline::{Ease, EasedTrack, TrackKey, sample_keys};
