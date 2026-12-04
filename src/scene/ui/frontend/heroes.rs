//! The shared UI elements (title, subtitle with its leaf dot, version) and the spots they live in.
//!
//! Layouts (`boot.rs`, `hub.rs`) only place empty [`HeroSlot`] spots. Each shared element
//! ([`SharedHero`]) is spawned once per front-end visit and *docked* as the child of a spot, so
//! UI layout places it in the same frame. It docks into its boot spot while its flight driver is 0
//! and into its lobby spot above 0; a spot change rebuilds its content at the spot's text size
//! (only ever while it is invisible, enforced by the tuning validation). Once every element has
//! left the boot spots, the boot layout ([`RetireAfterHandoff`]) is despawned.

use bevy::prelude::*;

use crate::scene::ui::theme::{CREAM_BRIGHT, LEAF, MUTED, PALE_GREEN};
use crate::scene::ui::widgets::display_text::{default_font, display_text};
use crate::scene::ui::widgets::fade::UiFade;
use crate::sdk::assets::frontend::UiHero;
use crate::sdk::schedule::FrontEnd;

use super::drivers::HeroDriver;

/// Display-font text: letters and spaces only.
pub const TITLE: &str = "SENTINEL";
/// Spaced out by hand: Bevy text has no letter-spacing setting.
pub const SUBTITLE: &str = "C R I M S O N   S H A D O W";
pub const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// Leaf dot edge and dot-to-text gap per subtitle text pixel (the boot design: 10 px at 13 px).
const LEAF_DOT_PER_PX: f32 = 10.0 / 13.0;
const LEAF_GAP_PER_PX: f32 = 10.0 / 13.0;

/// Which layout a spot belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spot {
    Boot,
    Lobby,
}

impl Spot {
    /// The spot a hero with this flight value lives in.
    pub fn for_flight(flight: f32) -> Self {
        if flight > 0.0 { Self::Lobby } else { Self::Boot }
    }
}

/// An empty place in a layout where a shared element docks, with the element's text size there.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct HeroSlot {
    pub hero: UiHero,
    pub spot: Spot,
    /// Text size of the element in this spot (px).
    pub px: f32,
}

/// Where a shared element is docked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Docked {
    pub slot: Entity,
    pub spot: Spot,
    pub px: f32,
}

/// A shared UI element (one per [`UiHero`] while in the front end).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SharedHero {
    pub hero: UiHero,
    pub docked: Option<Docked>,
}

/// Put on a layout root that holds boot spots: despawned once no shared element is docked in
/// it any more (it must outlive `AppState::Boot`, or it would take the docked elements along).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct RetireAfterHandoff;

/// A spot for `hero`. `node` positions it (margins, absolute placement); the spot hugs its
/// content (column, `align_self: FlexStart`) so its rect is the element's rect.
pub fn hero_slot(hero: UiHero, spot: Spot, px: f32, node: Node) -> impl Bundle {
    (
        Name::new(format!("Spot {hero:?} {spot:?}")),
        HeroSlot { hero, spot, px },
        Node {
            flex_direction: FlexDirection::Column,
            align_self: AlignSelf::FlexStart,
            ..node
        },
        Pickable::IGNORE,
    )
}

/// `OnEnter(FrontEnd)`: one undocked, hidden element per UI hero.
pub(super) fn spawn_heroes(mut commands: Commands) {
    for hero in UiHero::ALL {
        commands.spawn((
            Name::new(format!("Shared {hero:?}")),
            SharedHero { hero, docked: None },
            Node {
                flex_direction: FlexDirection::Column,
                ..default()
            },
            UiFade::default(),
            Visibility::Hidden,
            Pickable::IGNORE,
            DespawnOnExit(FrontEnd),
        ));
    }
}

/// Docks every element into the spot its flight driver asks for; hidden while that spot does
/// not exist yet (never drawn at the window corner). Runs before UI layout.
pub(super) fn dock_heroes(
    mut commands: Commands,
    mut heroes: Query<(Entity, &mut SharedHero, &mut Visibility)>,
    drivers: Query<&HeroDriver>,
    slots: Query<(Entity, &HeroSlot)>,
) {
    for (entity, mut shared, mut visibility) in &mut heroes {
        let flight = drivers
            .iter()
            .find(|driver| driver.hero == shared.hero)
            .map_or(0.0, |driver| driver.flight);
        let wanted = Spot::for_flight(flight);
        let Some((slot, spec)) = slots
            .iter()
            .find(|(_, slot)| slot.hero == shared.hero && slot.spot == wanted)
        else {
            if shared.docked.is_none() {
                visibility.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        let target = Docked { slot, spot: wanted, px: spec.px };
        if shared.docked == Some(target) {
            continue;
        }
        commands.entity(entity).insert(ChildOf(slot));
        if shared.docked.map(|docked| docked.px) != Some(spec.px) {
            commands.entity(entity).despawn_related::<Children>();
            spawn_content(&mut commands, entity, shared.hero, spec.px);
        }
        shared.docked = Some(target);
        visibility.set_if_neq(Visibility::Inherited);
    }
}

/// The element's look at `px` (the boot design, scaled for other sizes).
fn spawn_content(commands: &mut Commands, parent: Entity, hero: UiHero, px: f32) {
    match hero {
        UiHero::Title => {
            commands.spawn((display_text(TITLE, px, CREAM_BRIGHT), ChildOf(parent)));
        }
        UiHero::Subtitle => {
            let dot = (px * LEAF_DOT_PER_PX).round();
            let row = commands
                .spawn((
                    Name::new("Subtitle row"),
                    Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px((px * LEAF_GAP_PER_PX).round()),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    ChildOf(parent),
                ))
                .id();
            commands.spawn((
                Name::new("Leaf dot"),
                Node {
                    width: Val::Px(dot),
                    height: Val::Px(dot),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(LEAF),
                ChildOf(row),
            ));
            commands.spawn((display_text(SUBTITLE, px, PALE_GREEN), ChildOf(row)));
        }
        UiHero::Version => {
            commands.spawn((Name::new("Version"), Text::new(VERSION), default_font(px), TextColor(MUTED), ChildOf(parent)));
        }
    }
}

/// Despawns the boot layout once every element docks in a lobby spot.
pub(super) fn retire_boot_layout(
    mut commands: Commands,
    heroes: Query<&SharedHero>,
    retiring: Query<Entity, With<RetireAfterHandoff>>,
) {
    if retiring.is_empty() {
        return;
    }
    let all_in_lobby = heroes
        .iter()
        .all(|hero| hero.docked.is_some_and(|docked| docked.spot == Spot::Lobby));
    if all_in_lobby {
        for entity in &retiring {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::ui::widgets::display_text::display_safe;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn texts_fit_their_fonts_and_spots_follow_flight() {
        assert!(display_safe(TITLE));
        assert!(display_safe(SUBTITLE));
        assert!(VERSION.chars().all(|c| c.is_ascii_graphic()));
        assert_eq!(Spot::for_flight(0.0), Spot::Boot);
        assert_eq!(Spot::for_flight(0.001), Spot::Lobby);
        assert_eq!(Spot::for_flight(1.0), Spot::Lobby);
        assert_exact_eq!((13.0 * LEAF_DOT_PER_PX).round(), 10.0, "boot leaf dot stays 10 px");
    }
}
