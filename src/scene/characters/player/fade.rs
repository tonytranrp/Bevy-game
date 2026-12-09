//! Self fade (`Design/GAME-Camera.md` s9): when the camera comes closer than ~0.6 m the inside of the armour
//! must never show. `scene/camera/fade.rs` computes the player's `FadeAlpha` (1 = opaque); this hides the
//! shown body (the bound Sentinel, else the capsule) below `self_fade.hide_below` and shows it again above
//! `self_fade.show_above` (hysteresis: no flicker at the threshold).
//!
//! Why hiding and not a dither: the Sentinel is ~1.2M triangles over 167 glTF materials; a dithered material
//! needs an extended `StandardMaterial` per glTF material plus a matching depth-prepass discard (the game
//! camera has a depth prepass), which is the planned upgrade (`sdk/render/materials/dither_fade*.rs`).
//! Hiding costs nothing and is correct (no see-through armour), at the price of a pop instead of a fade.

use bevy::prelude::*;

use super::sentinel::SentinelModel;
use super::spawn::FallbackBody;
use crate::logic::player::Player;
use crate::scene::camera::fade::FadeAlpha;
use crate::sdk::animation::config::CharacterTuning;

/// The self fade's last decision (on the player).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelfFaded(pub bool);

/// `PostUpdate`: after every `Update` system (so this frame's `FadeAlpha`, written by the camera's fade pass
/// through commands, is seen), before visibility propagation.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        apply_self_fade.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
    );
}

/// Pure: hidden after this frame, from the fade alpha and whether it is hidden now (hysteresis).
pub fn hidden_after(alpha: f32, hidden_now: bool, tuning: &CharacterTuning) -> bool {
    if !alpha.is_finite() {
        return hidden_now;
    }
    if hidden_now { alpha < tuning.self_fade.show_above } else { alpha < tuning.self_fade.hide_below }
}

fn apply_self_fade(
    mut commands: Commands,
    tuning: Res<CharacterTuning>,
    players: Query<(Entity, &FadeAlpha, Option<&SelfFaded>), With<Player>>,
    mut models: Query<(&SentinelModel, &mut Visibility), Without<FallbackBody>>,
    mut capsules: Query<(&ChildOf, &mut Visibility), With<FallbackBody>>,
) {
    for (player, alpha, faded) in &players {
        let hidden_now = faded.is_some_and(|faded| faded.0);
        let hidden = hidden_after(alpha.0, hidden_now, &tuning);
        if faded.is_none() || hidden != hidden_now {
            commands.entity(player).insert(SelfFaded(hidden));
        }
        // Applied every frame (no-op when unchanged): a model bound while faded gets the state at once.
        let shown = if hidden { Visibility::Hidden } else { Visibility::Inherited };
        let mut has_model = false;
        for (model, mut visibility) in &mut models {
            if model.player == player {
                has_model = true;
                visibility.set_if_neq(shown);
            }
        }
        if !has_model {
            for (child_of, mut visibility) in &mut capsules {
                if child_of.parent() == player {
                    visibility.set_if_neq(shown);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_below_and_shows_above_with_hysteresis() {
        let t = CharacterTuning::fallback();
        assert!(!hidden_after(1.0, false, &t));
        assert!(hidden_after(0.3, false, &t));
        assert!(hidden_after(0.5, true, &t), "between the thresholds it stays hidden");
        assert!(!hidden_after(0.5, false, &t), "and stays shown");
        assert!(!hidden_after(0.6, true, &t));
        assert!(hidden_after(f32::NAN, true, &t));
    }

    #[test]
    fn fade_alpha_hides_the_capsule_of_a_player_without_a_model() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(CharacterTuning::fallback())
            .add_systems(Update, apply_self_fade);
        let player = app.world_mut().spawn((Player, FadeAlpha(1.0))).id();
        let capsule = app.world_mut().spawn((FallbackBody, Visibility::Inherited, ChildOf(player))).id();
        app.update();
        assert_eq!(app.world().get::<Visibility>(capsule), Some(&Visibility::Inherited));
        app.world_mut().entity_mut(player).insert(FadeAlpha(0.2));
        app.update();
        assert_eq!(app.world().get::<Visibility>(capsule), Some(&Visibility::Hidden));
        app.world_mut().entity_mut(player).insert(FadeAlpha(0.5));
        app.update();
        assert_eq!(app.world().get::<Visibility>(capsule), Some(&Visibility::Hidden), "hysteresis");
        app.world_mut().entity_mut(player).insert(FadeAlpha(0.9));
        app.update();
        assert_eq!(app.world().get::<Visibility>(capsule), Some(&Visibility::Inherited));
    }
}
