//! Fades (STUB until Phase 2's dithered armour/prop material): every frame the opacity each
//! `CameraFadeable` prop and the followed Sentinel should have is computed into [`FadeAlpha`]
//! (sight-line obstruction fade, self fade below `self_fade.start_m`). Nothing draws it yet; the
//! travel fade overlay (teleports) is planned with the UI fade.

use bevy::prelude::*;

use crate::sdk::camera::modifiers::obstruction::{CameraFadeable, fade_alpha};
use crate::sdk::camera::modifiers::self_fade::self_fade_alpha;
use crate::sdk::camera::{CameraBrain, CameraFollow, CameraTuning};
use crate::sdk::schedule::GameSet;

/// The opacity a prop or the Sentinel should be drawn with (1 = opaque).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct FadeAlpha(pub f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, compute_fades.in_set(GameSet::Presentation).after(crate::sdk::camera::CameraSet::Blend));
}

fn compute_fades(
    mut commands: Commands,
    tuning: Res<CameraTuning>,
    brains: Query<(&CameraBrain, &CameraFollow)>,
    transforms: Query<&Transform>,
    props: Query<(Entity, &Transform, &CameraFadeable, Option<&FadeAlpha>)>,
    alphas: Query<&FadeAlpha>,
) {
    for (brain, follow) in &brains {
        let (Some(pose), Ok(target)) = (brain.output, transforms.get(follow.0)) else { continue };
        let pivot = target.translation + Vec3::Y * tuning.orbit.pivot_height_m;
        let self_alpha =
            FadeAlpha(self_fade_alpha(pose.position.distance(pivot), tuning.self_fade.start_m, tuning.self_fade.end_m));
        if alphas.get(follow.0).ok() != Some(&self_alpha) {
            commands.entity(follow.0).insert(self_alpha);
        }
        for (entity, transform, fadeable, current) in &props {
            let alpha = FadeAlpha(fade_alpha(transform.translation, fadeable.radius_m, pose.position, pivot));
            if current != Some(&alpha) {
                commands.entity(entity).insert(alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::camera::CameraPose;

    #[test]
    fn props_on_the_sight_line_and_a_close_lens_fade() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).insert_resource(CameraTuning::fallback()).add_plugins(plugin);
        let player = app.world_mut().spawn(Transform::default()).id();
        let lens = Vec3::new(0.0, 1.55, 4.0);
        let brain = CameraBrain { output: Some(CameraPose { position: lens, ..default() }), ..default() };
        app.world_mut().spawn((brain, CameraFollow(player)));
        let tree = app.world_mut().spawn((Transform::from_xyz(0.0, 1.55, 2.0), CameraFadeable { radius_m: 0.3 })).id();
        let aside = app.world_mut().spawn((Transform::from_xyz(5.0, 1.55, 2.0), CameraFadeable { radius_m: 0.3 })).id();
        app.update();
        assert_eq!(app.world().get::<FadeAlpha>(tree), Some(&FadeAlpha(0.0)));
        assert_eq!(app.world().get::<FadeAlpha>(aside), Some(&FadeAlpha(1.0)));
        assert_eq!(app.world().get::<FadeAlpha>(player), Some(&FadeAlpha(1.0)), "4 m away: opaque");
    }
}
