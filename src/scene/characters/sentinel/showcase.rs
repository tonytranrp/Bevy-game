//! The character on a turntable in the hub, spawned from the armour parts the boot
//! screen already loaded (`CharacterParts`: arms, legs, body, hood and the static
//! cape), so it appears whole on its first frame instead of part by part.

use bevy::prelude::*;

use crate::events::messages::lobby::ShowcaseSpawned;
use crate::sdk::assets::handles::character::CharacterParts;
use crate::sdk::assets::plan::LoadingPlan;
use crate::sdk::schedule::{AppState, GameSet};

/// Used only when the loading plan is missing (its `character_feet_offset_m` is the
/// real value): the parts are modelled with the feet at y = -0.951.
const FALLBACK_FEET_OFFSET: f32 = 0.9514;

#[derive(Component, Debug)]
pub struct Showcase;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::MainMenu), spawn_showcase).add_systems(
        Update,
        turn_showcase.in_set(GameSet::Presentation).run_if(in_state(AppState::MainMenu)),
    );
}

fn spawn_showcase(
    mut commands: Commands,
    parts: Option<Res<CharacterParts>>,
    plan: Option<Res<LoadingPlan>>,
    mut spawned: MessageWriter<ShowcaseSpawned>,
) {
    let Some(parts) = parts else {
        warn!("armour parts were not loaded (stage skipped?): the hub shows no character");
        return;
    };
    let feet_offset = plan.map_or(FALLBACK_FEET_OFFSET, |plan| plan.presentation.character_feet_offset_m);
    let root = commands
        .spawn((
            Name::new("Showcase"),
            Showcase,
            Transform::from_xyz(0.0, feet_offset, 0.0),
            Visibility::default(),
            DespawnOnExit(AppState::MainMenu),
        ))
        .id();
    for part in &parts.parts {
        commands.spawn((Name::new(part.object_name.clone()), WorldAssetRoot(part.scene.clone()), ChildOf(root)));
    }
    spawned.write(ShowcaseSpawned { parts: parts.parts.len() });
}

/// Turns the showcase at the plan's `showcase_turn_speed` (radians per second).
fn turn_showcase(time: Res<Time>, plan: Option<Res<LoadingPlan>>, mut showcase: Query<&mut Transform, With<Showcase>>) {
    let Some(plan) = plan else { return };
    let angle = plan.presentation.showcase_turn_speed * time.delta_secs();
    for mut transform in &mut showcase {
        transform.rotate_y(angle);
    }
}
