//! Pad sensor: triggers `TeleportPadEntered` on a pad when the player steps onto it (once per visit).
//!
//! A pure geometric check of the player's feet against the pad (horizontal distance and a height band, from
//! `region_visuals.ron` `pad_sensor`), not a physics sensor: it does not depend on the player's collider.
//! Pads and the player are root entities, so their `Transform` is their world position (no frame lag).
//! Hysteresis: after firing, a pad re-arms only once the player is `rearm_margin_m` beyond every limit, so
//! standing on the rim does not fire again and again.

use bevy::prelude::*;

use crate::events::triggers::world::TeleportPadEntered;
use crate::logic::player::Player;
use crate::logic::world::current::TeleportPad;

use crate::sdk::world::config::visuals::{PadSensorTuning, RegionVisuals};

/// Per-pad sensor state (inserted with the pad's visual).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadSensor {
    /// Ready to fire on the next entry.
    pub armed: bool,
}

impl Default for PadSensor {
    fn default() -> Self {
        Self { armed: true }
    }
}

/// Pure: whether `offset` (feet minus pad origin) is on the pad, widened by `margin` on every limit.
fn on_pad(offset: Vec3, tuning: &PadSensorTuning, margin: f32) -> bool {
    offset.is_finite()
        && offset.xz().length() <= tuning.radius_m + margin
        && offset.y >= -(tuning.below_m + margin)
        && offset.y <= tuning.above_m + margin
}

/// Pure: one sensor step. Returns the new `armed` and whether the pad fires now.
pub fn sensor_step(armed: bool, offset: Vec3, tuning: &PadSensorTuning) -> (bool, bool) {
    if armed && on_pad(offset, tuning, 0.0) {
        (false, true)
    } else if !armed && !on_pad(offset, tuning, tuning.rearm_margin_m) {
        (true, false)
    } else {
        (armed, false)
    }
}

/// Observer: every pad gets a sensor.
pub(super) fn add_pad_sensor(add: On<Add<TeleportPad>>, mut commands: Commands) {
    commands.entity(add.event().entity).insert(PadSensor::default());
}

/// `InGame`: steps every pad sensor against the player and triggers `TeleportPadEntered` on entries.
pub(super) fn sense_pads(
    mut commands: Commands,
    visuals: Res<RegionVisuals>,
    players: Query<(Entity, &Transform), With<Player>>,
    mut pads: Query<(Entity, &Transform, &mut PadSensor), With<TeleportPad>>,
) {
    let Some((player, feet)) = players.iter().next() else {
        return;
    };
    for (pad, at, mut sensor) in &mut pads {
        let (armed, fire) = sensor_step(sensor.armed, feet.translation - at.translation, &visuals.pad_sensor);
        if armed != sensor.armed {
            sensor.armed = armed;
        }
        if fire {
            commands.trigger(TeleportPadEntered { entity: pad, by: player });
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const TUNING: PadSensorTuning = PadSensorTuning { radius_m: 1.5, below_m: 0.5, above_m: 2.0, rearm_margin_m: 0.75 };

    #[test]
    fn fires_once_per_visit_with_hysteresis() {
        let on = Vec3::new(1.0, 0.1, 0.5);
        let rim_out = Vec3::new(1.9, 0.0, 0.0); // off the pad but inside the re-arm margin
        let away = Vec3::new(2.3, 0.0, 0.0); // past radius + margin

        assert_eq!(sensor_step(true, on, &TUNING), (false, true), "first entry fires");
        assert_eq!(sensor_step(false, on, &TUNING), (false, false), "standing still does not fire again");
        assert_eq!(sensor_step(false, rim_out, &TUNING), (false, false), "stepping just off keeps it disarmed");
        assert_eq!(sensor_step(false, on, &TUNING), (false, false), "back on from the rim: no second fire");
        assert_eq!(sensor_step(false, away, &TUNING), (true, false), "leaving past the margin re-arms");
        assert_eq!(sensor_step(true, on, &TUNING), (false, true), "the next visit fires again");

        // Edges: exactly on the radius counts; the height band too.
        assert!(sensor_step(true, Vec3::new(1.5, 0.0, 0.0), &TUNING).1);
        assert!(!sensor_step(true, Vec3::new(0.0, 2.1, 0.0), &TUNING).1, "flying over");
        assert!(!sensor_step(true, Vec3::new(0.0, -0.6, 0.0), &TUNING).1, "below the pad");
        assert!(!sensor_step(true, Vec3::NAN, &TUNING).1);
        // Re-arm height edge: above + margin.
        assert_eq!(sensor_step(false, Vec3::new(0.0, 2.7, 0.0), &TUNING), (false, false));
        assert_eq!(sensor_step(false, Vec3::new(0.0, 2.8, 0.0), &TUNING), (true, false));
    }

    proptest! {
        /// Along any path, two fires are always separated by a step that was out past the re-arm margin.
        #[test]
        fn fires_need_a_real_exit_in_between(path in prop::collection::vec((-4.0f32..4.0, -2.0f32..4.0, -4.0f32..4.0), 1..60)) {
            let mut armed = true;
            let mut left_since_fire = true;
            for (x, y, z) in path {
                let offset = Vec3::new(x, y, z);
                let (next, fire) = sensor_step(armed, offset, &TUNING);
                if fire {
                    prop_assert!(left_since_fire, "fired twice without leaving");
                    prop_assert!(on_pad(offset, &TUNING, 0.0));
                    left_since_fire = false;
                }
                if !on_pad(offset, &TUNING, TUNING.rearm_margin_m) {
                    left_since_fire = true;
                }
                armed = next;
            }
        }
    }
}
