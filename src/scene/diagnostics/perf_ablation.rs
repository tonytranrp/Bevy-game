//! Ablation for the perf harness: hide a group of content (`ContentGroup` of the budget) by setting
//! `Visibility::Hidden` on its roots, and put the previous visibility back afterwards. The player's body
//! is hidden through the player entity (capsule, Sentinel levels and shadow proxy are all below it).

use bevy::prelude::*;

use crate::logic::player::Player;
use crate::sdk::assets::perf_budget::ContentGroup;
use crate::sdk::foliage::grass::GrassCover;
use crate::sdk::terrain::desc::TerrainRoot;
use crate::sdk::water::WaterSurfaces;

/// One hidden root and what to restore (`None` = it had no `Visibility`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Hidden {
    pub(super) entity: Entity,
    pub(super) previous: Option<Visibility>,
}

/// The roots of every content group.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Content<'w, 's> {
    terrain: Query<'w, 's, (Entity, Option<&'static Visibility>), With<TerrainRoot>>,
    players: Query<'w, 's, (Entity, Option<&'static Visibility>), With<Player>>,
    foliage: Query<'w, 's, (Entity, Option<&'static Visibility>), With<GrassCover>>,
    water: Query<'w, 's, (Entity, Option<&'static Visibility>), With<WaterSurfaces>>,
}

/// Hides `group`; returns what was hidden.
pub(super) fn hide(commands: &mut Commands, content: &Content, group: ContentGroup) -> Vec<Hidden> {
    let roots: Vec<(Entity, Option<Visibility>)> = match group {
        ContentGroup::Terrain => {
            content.terrain.iter().map(|(entity, visibility)| (entity, visibility.copied())).collect()
        }
        ContentGroup::PlayerBody => {
            content.players.iter().map(|(entity, visibility)| (entity, visibility.copied())).collect()
        }
        ContentGroup::Foliage => {
            content.foliage.iter().map(|(entity, visibility)| (entity, visibility.copied())).collect()
        }
        ContentGroup::Water => content.water.iter().map(|(entity, visibility)| (entity, visibility.copied())).collect(),
    };
    roots
        .into_iter()
        .map(|(entity, previous)| {
            commands.entity(entity).insert(Visibility::Hidden);
            Hidden { entity, previous }
        })
        .collect()
}

/// Puts back what [`hide`] changed (despawned roots are skipped).
pub(super) fn restore(commands: &mut Commands, hidden: Vec<Hidden>) {
    for Hidden { entity, previous } in hidden {
        let Ok(mut entity) = commands.get_entity(entity) else { continue };
        match previous {
            Some(visibility) => {
                entity.insert(visibility);
            }
            None => {
                entity.remove::<Visibility>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hide_then_restore_puts_every_root_back() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let terrain = app.world_mut().spawn((TerrainRoot, Visibility::Visible)).id();
        let player = app.world_mut().spawn(Player).id();
        app.add_systems(Update, |mut commands: Commands, content: Content, mut done: Local<u32>| {
            *done += 1;
            if *done == 1 {
                let hidden = hide(&mut commands, &content, ContentGroup::Terrain);
                assert_eq!(hidden.len(), 1);
                let hidden_body = hide(&mut commands, &content, ContentGroup::PlayerBody);
                commands.insert_resource(Stash(hidden.into_iter().chain(hidden_body).collect()));
            }
        });
        app.update();
        assert_eq!(app.world().get::<Visibility>(terrain), Some(&Visibility::Hidden));
        assert_eq!(app.world().get::<Visibility>(player), Some(&Visibility::Hidden));
        let stash = app.world_mut().remove_resource::<Stash>().expect("stash").0;
        app.add_systems(PostUpdate, move |mut commands: Commands, mut once: Local<bool>| {
            if !*once {
                *once = true;
                restore(&mut commands, stash.clone());
            }
        });
        app.update();
        assert_eq!(app.world().get::<Visibility>(terrain), Some(&Visibility::Visible));
        assert_ne!(app.world().get::<Visibility>(player), Some(&Visibility::Hidden), "shown again");
    }

    #[derive(Resource)]
    struct Stash(Vec<Hidden>);
}
