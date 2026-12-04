//! Moves the shared UI elements: `UiTransform` (translation + uniform scale, around the node
//! centre) from their hero drivers, and their opacity (`UiFade`).
//!
//! An element docked in its lobby spot with flight `f` < 1 is drawn on the way from its boot
//! spot rect to its lobby spot rect (both read from the last UI layout); drift and zoom are
//! added on top. If the lobby rect is not laid out yet (the frame it docks) it stays invisible
//! for that frame instead of jumping.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};

use crate::scene::ui::widgets::fade::UiFade;
use crate::sdk::assets::frontend::{FrontEndTuning, UiHero};

use super::drivers::HeroDriver;
use super::heroes::{HeroSlot, SharedHero, Spot};

/// Smallest spot height (logical px) that counts as laid out.
const MIN_RECT_PX: f32 = 1.0;

/// Last laid-out rect of every spot (logical px, y down), kept after the spot is gone.
#[derive(Resource, Debug, Default, Clone)]
pub struct SpotRects(pub HashMap<(UiHero, Spot), Rect>);

/// Pure: translation and uniform scale that draw an element laid out at `to` as if it were at
/// `lerp(from, to, flight)`, plus `drift` (px) and `zoom` (extra scale). Scale pivots on the
/// node centre (Bevy UI), so only centres and heights matter.
pub fn flight_transform(from: Rect, to: Rect, flight: f32, drift: Vec2, zoom: f32) -> (Vec2, f32) {
    let t = flight.clamp(0.0, 1.0);
    let centre = from.center().lerp(to.center(), t) + drift;
    let start_scale = if to.height() > 0.0 { from.height() / to.height() } else { 1.0 };
    let scale = (start_scale + (1.0 - start_scale) * t) * (1.0 + zoom);
    (centre - to.center(), scale)
}

/// Reads the spot rects of the last layout, only for spots that hold their element: an empty
/// spot has no size, and a boot spot that its element has left moves when the boot column reflows
/// (the flight must start from where the element really was).
pub(super) fn record_spot_rects(
    slots: Query<(Entity, &HeroSlot, &ComputedNode, &UiGlobalTransform)>,
    heroes: Query<&SharedHero>,
    mut rects: ResMut<SpotRects>,
) {
    for (entity, slot, node, transform) in &slots {
        let holds_its_element = heroes
            .iter()
            .any(|hero| hero.docked.is_some_and(|docked| docked.slot == entity));
        if !holds_its_element {
            continue;
        }
        let scale = node.inverse_scale_factor;
        let size = node.size * scale;
        if size.y < MIN_RECT_PX {
            continue;
        }
        let rect = Rect::from_center_size(transform.translation * scale, size);
        if rects.0.get(&(slot.hero, slot.spot)) != Some(&rect) {
            rects.0.insert((slot.hero, slot.spot), rect);
        }
    }
}

/// Places every docked element from its driver (before UI layout, so it shows this frame).
pub(super) fn place_heroes(
    tuning: Res<FrontEndTuning>,
    rects: Res<SpotRects>,
    drivers: Query<&HeroDriver>,
    mut heroes: Query<(&SharedHero, &mut UiTransform, &mut UiFade)>,
) {
    for (shared, mut transform, mut fade) in &mut heroes {
        let (Some(docked), Some(driver)) = (shared.docked, drivers.iter().find(|driver| driver.hero == shared.hero))
        else {
            continue;
        };
        let motion = tuning.hero(shared.hero);
        let drift = motion.map_or(Vec2::ZERO, |motion| Vec2::from_array(motion.drift_px)) * driver.drift;
        let zoom = motion.map_or(0.0, |motion| motion.zoom) * driver.zoom;
        let in_place = (drift, 1.0 + zoom, true);
        let (translation, scale, laid_out) = match docked.spot {
            Spot::Boot => in_place,
            Spot::Lobby if driver.flight >= 1.0 => in_place,
            Spot::Lobby => match (rects.0.get(&(shared.hero, Spot::Boot)), rects.0.get(&(shared.hero, Spot::Lobby))) {
                (None, _) => in_place,
                (Some(from), Some(to)) if to.height() >= MIN_RECT_PX => {
                    let (translation, scale) = flight_transform(*from, *to, driver.flight, drift, zoom);
                    (translation, scale, true)
                }
                (Some(_), _) => (Vec2::ZERO, 1.0, false),
            },
        };
        let wanted = UiTransform {
            translation: Val2::px(translation.x, translation.y),
            scale: Vec2::splat(scale),
            ..default()
        };
        transform.set_if_neq(wanted);
        let alpha = if laid_out { driver.alpha.clamp(0.0, 1.0) } else { 0.0 };
        fade.set_if_neq(UiFade { alpha });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_corners(Vec2::new(x, y), Vec2::new(x + w, y + h))
    }

    #[test]
    fn flight_maps_boot_rect_to_lobby_rect() {
        // Boot title 56 px high at (96, 190); lobby title 104 px high at (96, 180).
        let from = rect(96.0, 190.0, 238.0, 56.0);
        let to = rect(96.0, 180.0, 442.0, 104.0);

        let (translation, scale) = flight_transform(from, to, 0.0, Vec2::ZERO, 0.0);
        assert!((scale - 56.0 / 104.0).abs() < 1e-5, "starts at the boot size");
        assert!((to.center() + translation - from.center()).length() < 1e-4, "starts at the boot centre");

        let (translation, scale) = flight_transform(from, to, 1.0, Vec2::ZERO, 0.0);
        assert_eq!((translation, scale), (Vec2::ZERO, 1.0), "lands exactly in the lobby spot");

        let (translation, scale) = flight_transform(from, to, 0.5, Vec2::new(4.0, -2.0), 0.1);
        let midpoint = from.center().lerp(to.center(), 0.5) + Vec2::new(4.0, -2.0);
        assert!((to.center() + translation - midpoint).length() < 1e-4);
        assert!((scale - (56.0 / 104.0 + (1.0 - 56.0 / 104.0) * 0.5) * 1.1).abs() < 1e-5);

        // Docked in place (same rect): only drift and zoom remain.
        let (translation, scale) = flight_transform(to, to, 0.0, Vec2::new(-28.0, -14.0), 0.08);
        assert_eq!((translation, scale), (Vec2::new(-28.0, -14.0), 1.08));
        // A zero-height target never divides by zero.
        let (_, scale) = flight_transform(from, rect(0.0, 0.0, 0.0, 0.0), 0.0, Vec2::ZERO, 0.0);
        assert_exact_eq!(scale, 1.0);
    }
}
