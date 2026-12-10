//! Footsteps -> presentation: every `Footstep` the Sentinel's cycles fire (one per contact, stride-synced: the
//! event clips run at the cycle phase rate, `sdk/animation/sentinel.rs`) puts a small dust puff at the foot's
//! contact point. Placeholder look: a few shared low-poly spheres that rise, grow and shrink away (no particle
//! crate: `bevy_hanabi` is planned in `sdk/render/vfx.rs`, not a dependency yet). Audio stays a stub.
//!
//! Ground-type hook: [`ground_kind`] classifies the contact (terrain soil, steep terrain rock, or a prop) from the
//! terrain sample; it picks the dust colour today and is where footstep sounds and the terrain's splat layer at
//! the foot will plug in (`sdk/terrain` does not expose layer weights yet).

use bevy::prelude::*;

use super::sentinel::SentinelModel;
use crate::events::triggers::animation::{Foot, Footstep};
use crate::sdk::animation::config::{CharacterTuning, FootstepTuning};
use crate::sdk::animation::rig::{FootIk, RigBinding};
use crate::sdk::terrain::TerrainQuery;

/// What the foot came down on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundKind {
    /// Terrain flatter than `FootstepTuning::rock_slope_deg`.
    Soil,
    /// Steep terrain.
    Rock,
    /// Not on the terrain (a prop, a platform).
    Prop,
}

/// Pure: the ground kind from the terrain's normal at the contact (`None` = not over the terrain).
pub fn ground_kind(terrain_normal: Option<Vec3>, rock_slope_deg: f32) -> GroundKind {
    match terrain_normal {
        None => GroundKind::Prop,
        Some(normal) if normal.y.clamp(-1.0, 1.0).acos() >= rock_slope_deg.to_radians() => GroundKind::Rock,
        Some(_) => GroundKind::Soil,
    }
}

/// One dust sphere.
#[derive(Component, Debug, Clone, Copy)]
struct DustPuff {
    age_s: f32,
    velocity: Vec3,
}

/// The shared puff mesh and one material per ground kind.
#[derive(Resource, Debug, Clone)]
struct DustAssets {
    mesh: Handle<Mesh>,
    soil: Handle<StandardMaterial>,
    rock: Handle<StandardMaterial>,
    prop: Handle<StandardMaterial>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, make_assets)
        .add_systems(Update, age_puffs.run_if(in_state(crate::sdk::schedule::GameState::Playing)))
        .add_observer(on_footstep);
}

fn make_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut material = |rgba: [f32; 4]| {
        materials.add(StandardMaterial {
            base_color: Color::srgba(rgba[0], rgba[1], rgba[2], rgba[3]),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })
    };
    let assets = DustAssets {
        mesh: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap_or_else(|_| Sphere::new(1.0).mesh().uv(8, 6))),
        soil: material([0.52, 0.44, 0.33, 0.45]),
        rock: material([0.55, 0.55, 0.53, 0.35]),
        prop: material([0.5, 0.5, 0.5, 0.25]),
    };
    commands.insert_resource(assets);
}

/// Pure: the start velocities of a burst of `count` puffs (evenly round the foot, rising).
pub fn puff_velocities(count: u32, tuning: &FootstepTuning) -> Vec<Vec3> {
    (0..count)
        .map(|i| {
            let angle = std::f32::consts::TAU * crate::utils::math::cast::u32_to_f32(i)
                / crate::utils::math::cast::u32_to_f32(count.max(1));
            Vec3::new(angle.cos() * tuning.spread_mps, tuning.rise_mps, angle.sin() * tuning.spread_mps)
        })
        .collect()
}

/// Pure: a puff's scale over its life (grows, then shrinks to nothing); 0 when it is over.
pub fn puff_scale(age_s: f32, tuning: &FootstepTuning) -> f32 {
    let u = (age_s / tuning.life_s).clamp(0.0, 1.0);
    tuning.radius_m * (1.0 + (tuning.grow - 1.0) * u) * (1.0 - u * u)
}

/// Observer: a footstep on a Sentinel's animation player -> a dust puff at that foot.
fn on_footstep(
    step: On<Footstep>,
    tuning: Res<CharacterTuning>,
    assets: Option<Res<DustAssets>>,
    models: Query<(&SentinelModel, &RigBinding, Option<&FootIk>)>,
    globals: Query<&GlobalTransform>,
    terrain: TerrainQuery,
    mut commands: Commands,
) {
    let footsteps = tuning.footsteps;
    let Some(assets) = assets.filter(|_| footsteps.dust) else { return };
    let player_entity = step.trigger().target;
    let Some((_, binding, ik)) = models.iter().find(|(model, ..)| model.animation_player == player_entity) else {
        return;
    };
    let side = match step.foot {
        Foot::Left => 0,
        Foot::Right => 1,
    };
    let Some(ankle) = binding
        .legs
        .get(side)
        .and_then(|leg| leg.ik.and_then(|chain| leg.joints.get(chain.joints[5])))
        .and_then(|bone| globals.get(bone.entity).ok())
    else {
        return;
    };
    let at = ankle.translation();
    let ground_y =
        ik.and_then(|ik| ik.report.ground.get(side).copied().flatten()).unwrap_or(at.y - footsteps.ankle_height_m);
    let kind = ground_kind(terrain.normal_at(at.xz()), footsteps.rock_slope_deg);
    let material = match kind {
        GroundKind::Soil => assets.soil.clone(),
        GroundKind::Rock => assets.rock.clone(),
        GroundKind::Prop => assets.prop.clone(),
    };
    let contact = Vec3::new(at.x, ground_y + footsteps.radius_m * 0.5, at.z);
    for velocity in puff_velocities(footsteps.puffs, &footsteps) {
        commands.spawn((
            Name::new("Footstep dust"),
            DustPuff { age_s: 0.0, velocity },
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(contact).with_scale(Vec3::splat(footsteps.radius_m)),
            bevy::light::NotShadowCaster,
            // Gone with the game (menu, loading screens); frozen while paused like the rest of the world.
            DespawnOnExit(crate::sdk::schedule::AppState::InGame),
        ));
    }
}

fn age_puffs(
    time: Res<Time>,
    tuning: Res<CharacterTuning>,
    mut commands: Commands,
    mut puffs: Query<(Entity, &mut DustPuff, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let footsteps = &tuning.footsteps;
    for (entity, mut puff, mut transform) in &mut puffs {
        puff.age_s += dt;
        if puff.age_s >= footsteps.life_s {
            commands.entity(entity).despawn();
            continue;
        }
        transform.translation += puff.velocity * dt;
        puff.velocity *= (1.0 - footsteps.drag_per_s * dt).max(0.0);
        transform.scale = Vec3::splat(puff_scale(puff.age_s, footsteps).max(1e-4));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_kinds_from_the_slope() {
        assert_eq!(ground_kind(None, 35.0), GroundKind::Prop);
        assert_eq!(ground_kind(Some(Vec3::Y), 35.0), GroundKind::Soil);
        let steep = Quat::from_rotation_x(40f32.to_radians()) * Vec3::Y;
        assert_eq!(ground_kind(Some(steep), 35.0), GroundKind::Rock);
    }

    #[test]
    fn puffs_spread_round_the_foot_and_fade_out() {
        let t = CharacterTuning::fallback().footsteps;
        let v = puff_velocities(6, &t);
        assert_eq!(v.len(), 6);
        assert!(v.iter().map(|v| v.with_y(0.0)).sum::<Vec3>().length() < 1e-4, "balanced");
        assert!(v.iter().all(|v| (v.y - t.rise_mps).abs() < 1e-6));
        assert!((puff_scale(0.0, &t) - t.radius_m).abs() < 1e-6);
        assert!(puff_scale(t.life_s * 0.5, &t) > t.radius_m, "grows");
        assert!(puff_scale(t.life_s, &t) < 1e-6, "gone at the end");
    }
}
