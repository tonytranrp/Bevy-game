//! `PlayerQuery`: one system parameter with handy player lookups.

use bevy::{ecs::system::SystemParam, prelude::*};

use crate::events::messages::player::MovementMode;
use crate::logic::player::components::{CurrentMovementMode, Player, PlayerView};

#[derive(SystemParam)]
pub struct PlayerQuery<'w, 's> {
    players: Query<'w, 's, (Entity, &'static PlayerView, &'static CurrentMovementMode), With<Player>>,
}

#[expect(dead_code, reason = "toolkit API: used by upcoming features (interaction, AI, audio)")]
impl PlayerQuery<'_, '_> {
    /// The (first) player entity.
    pub fn entity(&self) -> Option<Entity> {
        self.players.iter().next().map(|(entity, _, _)| entity)
    }

    /// Positions and directions of the (first) player.
    pub fn view(&self) -> Option<&PlayerView> {
        self.players.iter().next().map(|(_, view, _)| view)
    }

    pub fn mode(&self) -> Option<MovementMode> {
        self.players.iter().next().map(|(_, _, mode)| mode.0)
    }

    pub fn eye(&self) -> Option<Vec3> {
        self.view().map(|view| view.eye)
    }

    /// Ray from the eye along the aim direction (for interaction and shooting).
    pub fn aim_ray(&self) -> Option<Ray3d> {
        let view = self.view()?;
        let direction = Dir3::new(view.aim).ok()?;
        Some(Ray3d::new(view.eye, direction))
    }
}
