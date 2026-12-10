//! Animation helpers over Bevy's animation graph.
//!
//! - `timeline.rs`: eased keyframe tracks (`Ease`, `TrackKey`, `EasedTrack`, a `Curve<f32>`), pure.
//! - `channel.rs`: `DriverField` + `FieldChannel`, a custom `AnimatableProperty` that lets an
//!   `AnimationClip` animate one `f32` field of a "driver" component (presentation systems then map
//!   the driver to UI, camera or materials, which are not directly animatable).
//! - `rig/`: the Sentinel leg rig rules (typed JSON data, asset loader, pure maths, binding, live followers).
//! - `gaze.rs`: head look-at (eye-head coordination limits, springs) applied to a rigid head node.
//! - `secondary.rs`: whole-body lean into acceleration / turns and the landing dip (Root, before the foot IK).
//! - `config.rs`: `CharacterTuning` (`assets/config/character.ron`): clips, strides, blend speeds.
//! - `locomotion.rs`: the Sentinel's blend rule (speed / air / landing / crouch -> node weights and clip
//!   times), pure.
//! - `sentinel.rs`: the Sentinel's animation graph (masks per body part, footstep event clips) and how a
//!   locomotion state is shown on its animation player.
//!
//! Nothing to register for the helpers: `AnimationPlugin` comes with `DefaultPlugins`.

pub mod channel;
pub mod config;
pub mod gaze;
pub mod locomotion;
pub mod rig;
pub mod secondary;
pub mod sentinel;
pub mod timeline;

pub use channel::{DriverField, add_driver_track};
pub use timeline::{Ease, EasedTrack, TrackKey, sample_keys};
