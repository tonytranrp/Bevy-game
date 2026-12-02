//! The character on a turntable in the hub, assembled from every part listed
//! in the region manifests (arms, legs, body, hood and the static cape).

use bevy::prelude::*;

use crate::events::messages::lobby::ShowcaseSpawned;
use crate::sdk::assets::handles::character::CharacterManifests;
use crate::sdk::assets::loaders::parts_manifest::PartsManifest;
use crate::sdk::schedule::{AppState, GameSet};

/// The parts are modelled with the feet at y = -0.951; lift them onto the floor.
const FEET_OFFSET: f32 = 0.9514;
/// Radians per second.
const TURN_SPEED: f32 = 0.18;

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
    asset_server: Res<AssetServer>,
    manifests: Res<CharacterManifests>,
    parts: Res<Assets<PartsManifest>>,
    mut spawned: MessageWriter<ShowcaseSpawned>,
) {
    let root = commands
        .spawn((
            Name::new("Showcase"),
            Showcase,
            Transform::from_xyz(0.0, FEET_OFFSET, 0.0),
            Visibility::default(),
            DespawnOnExit(AppState::MainMenu),
        ))
        .id();

    let mut count = 0;
    for (region, handle) in manifests.regions() {
        let Some(manifest) = parts.get(handle) else {
            warn!("manifest for {region} is not loaded");
            continue;
        };
        for entry in &manifest.0 {
            // The simulated cape replaces the static one later; show the static one here.
            if entry.file.starts_with("Cloth/") {
                continue;
            }
            let scene = asset_server.load(format!("{region}/{}#Scene0", entry.file));
            commands.spawn((Name::new(entry.object_name.clone()), WorldAssetRoot(scene), ChildOf(root)));
            count += 1;
        }
    }
    spawned.write(ShowcaseSpawned { parts: count });
}

fn turn_showcase(time: Res<Time>, mut showcase: Query<&mut Transform, With<Showcase>>) {
    for mut transform in &mut showcase {
        transform.rotate_y(TURN_SPEED * time.delta_secs());
    }
}
