//! Between the live game and `GameSaveV2`: [`capture_game`] reads the game id (`slots.rs`), the world
//! (`logic/world/persist.rs`) and the player's spot; [`apply_game`] adopts the save's game, restores the world and
//! arranges the arrival:
//!
//! - in the game: the saved region is re-entered through the normal region life cycle (`PendingRegion` +
//!   `LoadingRegion`), even when it is the current one, so every region entity is rebuilt from the restored
//!   ledgers; the player is then put at the saved spot (`ArrivalOverride` -> `PlacePlayerRequested`, contract C1);
//! - in the menu: the next "Entering the world" goes to the saved region (`ResumeRegion`), same arrival.

use bevy::prelude::*;

use crate::logic::player::Player;
use crate::logic::world::current::PendingRegion;
use crate::logic::world::persist::{capture, restore};
use crate::logic::world::placement::ArrivalOverride;
use crate::logic::world::{CurrentRegion, PlayerPlacement};
use crate::sdk::save::dto::game::{GameId, GameSaveV2, PlayerSaveV1};
use crate::sdk::schedule::AppState;
use crate::sdk::world::{RegionCatalog, RegionId};

use super::autosave::AutosaveGate;
use super::slots::SaveSession;

/// The current game as a save: the world plus the player's spot. A spot the player is about to be put at wins
/// over where the body stands: a loaded save's spot still waiting for its region (`ArrivalOverride`), then a
/// pending arrival placement, then the player's transform.
pub fn capture_game(world: &mut World) -> GameSaveV2 {
    let arriving = world
        .get_resource::<ArrivalOverride>()
        .map(|spot| PlayerSaveV1 { region: spot.region.clone(), at: spot.at.into() });
    let region = world.get_resource::<CurrentRegion>().and_then(|current| current.region().cloned());
    let pending =
        world.get_resource::<PlayerPlacement>().and_then(|placement| placement.pending.map(|pending| pending.at));
    let standing = || {
        let mut players = world.query_filtered::<&Transform, With<Player>>();
        players.iter(world).next().copied()
    };
    let spot = pending.or_else(standing);
    let player = arriving.or_else(|| region.zip(spot).map(|(region, at)| PlayerSaveV1 { region, at: at.into() }));
    let game_id = world.get_resource::<SaveSession>().map_or_else(GameId::fresh, |session| session.game_id);
    GameSaveV2 { game_id, world: capture(world), player }
}

/// The first region a save refers to that the catalog does not know, if any.
pub fn unknown_region(save: &GameSaveV2, catalog: &RegionCatalog) -> Option<RegionId> {
    let current = save.world.current.as_ref().map(|visit| &visit.region);
    let player = save.player.as_ref().map(|player| &player.region);
    current.into_iter().chain(player).find(|region| catalog.region(region).is_none()).cloned()
}

/// Restores `save` and arranges the arrival (see the module doc). The caller checked `unknown_region` first.
pub fn apply_game(world: &mut World, save: &GameSaveV2) {
    restore(world, &save.world);
    if let Some(mut session) = world.get_resource_mut::<SaveSession>() {
        session.adopt(save.game_id);
    }
    if let Some(mut gate) = world.get_resource_mut::<AutosaveGate>() {
        gate.loaded = true;
    }
    match &save.player {
        Some(player) => {
            world.insert_resource(ArrivalOverride { region: player.region.clone(), at: player.at.to_transform() });
        }
        None => {
            world.remove_resource::<ArrivalOverride>();
        }
    }
    let in_game = world.get_resource::<State<AppState>>().is_some_and(|state| *state.get() == AppState::InGame);
    if !in_game {
        return;
    }
    let target = save.world.current.as_ref().map(|visit| (visit.region.clone(), visit.point.clone())).or_else(|| {
        let catalog = world.get_resource::<RegionCatalog>()?;
        let region = save.player.as_ref().map_or(&catalog.start_region, |player| &player.region);
        catalog.region(region).map(|entry| (entry.id.clone(), entry.entry_point.clone()))
    });
    let Some((region, point)) = target else {
        warn!("loaded save names no region to enter: staying where the player is");
        return;
    };
    world.insert_resource(PendingRegion { region, point });
    if let Some(mut next) = world.get_resource_mut::<NextState<AppState>>() {
        next.set(AppState::LoadingRegion);
    }
}
