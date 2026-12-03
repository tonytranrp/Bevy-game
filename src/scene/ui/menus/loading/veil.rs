//! Fades between a loading screen and the next screen.
//!
//! - The loading veil (on each loading screen) fades in as the screen fades out
//!   (`LoadingProgress::fade_out`).
//! - When a `Fade` loading state exits, a transition veil in the same colour covers the
//!   new screen and fades away over the left screen's `fade_in_secs`. It is the only
//!   loading entity that outlives its state, and it despawns itself. A hand-off screen
//!   (`AwaitContinue`, Boot) has no veil: its shared elements carry into the next screen.
//!
//! With reduced motion both are instant (no veil at all).

use bevy::prelude::*;

use crate::logic::loading::LoadingProgress;
use crate::scene::ui::theme::FOREST;
use crate::sdk::assets::plan::{LoadingPlan, LoadingScreenId, ScreenExit};
use crate::sdk::schedule::GameSet;
use crate::sdk::settings::AccessibilitySettings;

use super::in_loading_screen;

/// Above every loading and menu element.
const VEIL_Z: i32 = 100;

/// Full-screen cover of a loading screen; its alpha follows `LoadingProgress::fade_out`.
#[derive(Component, Debug)]
pub(super) struct LoadingVeil;

/// Cover left behind when a loading state exits; fades out, then despawns itself.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct TransitionVeil {
    /// Real seconds left.
    pub remaining: f32,
    /// Real seconds of the whole fade.
    pub total: f32,
}

pub(super) fn plugin(app: &mut App) {
    for screen in LoadingScreenId::ALL {
        app.add_systems(OnExit(screen.loading_state()), spawn_transition_veil(screen));
    }
    app.add_systems(
        Update,
        (
            update_loading_veil.run_if(in_loading_screen.and_then(resource_exists::<LoadingProgress>)),
            fade_transition_veil.run_if(any_with_component::<TransitionVeil>),
        )
            .in_set(GameSet::Presentation),
    );
}

/// A full-screen node in `color`, above everything, that never takes the pointer.
fn veil_node(color: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(color),
        GlobalZIndex(VEIL_Z),
        Pickable::IGNORE,
    )
}

/// The loading veil, fully transparent at first. The caller adds `DespawnOnExit`.
pub(super) fn loading_veil() -> impl Bundle {
    (Name::new("Loading veil"), LoadingVeil, veil_node(FOREST.with_alpha(0.0)))
}

fn update_loading_veil(
    progress: Res<LoadingProgress>,
    mut veils: Query<&mut BackgroundColor, With<LoadingVeil>>,
) {
    let color = FOREST.with_alpha(progress.fade_out.clamp(0.0, 1.0));
    for mut background in &mut veils {
        background.set_if_neq(BackgroundColor(color));
    }
}

/// `OnExit` of a loading state: covers the next screen, unless the fade is instant.
fn spawn_transition_veil(
    screen: LoadingScreenId,
) -> impl FnMut(Commands, Option<Res<LoadingPlan>>, Res<AccessibilitySettings>) {
    move |mut commands, plan, a11y| {
        let fade_in = plan
            .as_ref()
            .and_then(|plan| plan.screen(screen))
            .filter(|screen_plan| screen_plan.exit == ScreenExit::Fade)
            .map_or(0.0, |screen_plan| screen_plan.fade_in_secs);
        if a11y.reduced_motion || fade_in <= 0.0 {
            return;
        }
        commands.spawn((
            Name::new("Transition veil"),
            TransitionVeil { remaining: fade_in, total: fade_in },
            veil_node(FOREST),
        ));
    }
}

fn fade_transition_veil(
    mut commands: Commands,
    time: Res<Time<Real>>,
    a11y: Res<AccessibilitySettings>,
    mut veils: Query<(Entity, &mut TransitionVeil, &mut BackgroundColor)>,
) {
    for (entity, mut veil, mut background) in &mut veils {
        veil.remaining -= time.delta_secs();
        if a11y.reduced_motion || veil.remaining <= 0.0 || veil.total <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        background.set_if_neq(BackgroundColor(FOREST.with_alpha(veil.remaining / veil.total)));
    }
}
