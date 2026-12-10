//! Reduce flashing (`AccessibilitySettings::reduce_flashing`): right after the front-end clips write the glow
//! drivers, the glow pulse keeps only part of its swing and the visor power-up ramps in instead of switching on
//! (`AccessibilitySettings::damped_pulse` / `damped_visor`). Every consumer (the loading glow, the 3D visor, the
//! camera) reads the damped `GlowDriver`, so they all calm down together.
//!
//! The clips write the driver only while they play, so the undamped values are remembered from the frames they
//! changed it (a write of this system is not a change for itself) and the ramp keeps moving after a clip ended.

use bevy::prelude::*;

use crate::sdk::settings::AccessibilitySettings;

use super::drivers::GlowDriver;

/// The clips' last values and the visor glow last shown.
#[derive(Default)]
pub(super) struct FlashState {
    clip: Option<GlowDriver>,
    shown_visor: Option<f32>,
}

/// `FrontEndSystems`, after the clips: damps the glow drivers (see the module doc).
pub(super) fn damp_flashing(
    time: Res<Time<Real>>,
    settings: Option<Res<AccessibilitySettings>>,
    mut glow: Query<&mut GlowDriver>,
    mut state: Local<FlashState>,
) {
    let Some(settings) = settings.filter(|settings| settings.reduce_flashing) else {
        *state = FlashState::default();
        return;
    };
    for mut driver in &mut glow {
        if driver.is_changed() || state.clip.is_none() {
            state.clip = Some(*driver);
        }
        let Some(clip) = state.clip else { continue };
        let visor = state.shown_visor.map_or(0.0, |shown| settings.damped_visor(shown, clip.visor, time.delta_secs()));
        state.shown_visor = Some(visor);
        let damped = GlowDriver { visor, pulse: settings.damped_pulse(clip.pulse) };
        driver.set_if_neq(damped);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;

    #[test]
    fn the_visor_ramps_in_and_the_pulse_is_damped() {
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
            .insert_resource(AccessibilitySettings { reduce_flashing: true, ..default() })
            .add_systems(Update, damp_flashing);
        let driver = app.world_mut().spawn(GlowDriver { visor: 0.0, pulse: 0.0 }).id();
        app.update();
        app.update();
        // A clip switches the visor on and pulses once, in one frame, then stops writing.
        app.world_mut().entity_mut(driver).insert(GlowDriver { visor: 1.0, pulse: 1.0 });
        app.update();
        let first = *app.world().get::<GlowDriver>(driver).expect("driver");
        assert!(first.visor < 0.2, "no jump to full: {first:?}");
        assert!(first.pulse <= 0.25 + 1e-6, "{first:?}");
        for _ in 0..20 {
            app.update();
        }
        let later = *app.world().get::<GlowDriver>(driver).expect("driver");
        assert!(later.visor > 0.99, "the ramp arrives after the clip stopped: {later:?}");

        app.world_mut().resource_mut::<AccessibilitySettings>().reduce_flashing = false;
        app.world_mut().entity_mut(driver).insert(GlowDriver { visor: 1.0, pulse: 1.0 });
        app.update();
        assert_eq!(app.world().get::<GlowDriver>(driver).map(|glow| glow.pulse.to_bits()), Some(1.0f32.to_bits()));
    }
}
