//! Colours and shared sizes of the green valley theme (Design/README.md "Style").
//!
//! Style constants, not tuning: timings and speeds live in the loading plan
//! (`assets/config/loading_plan.ron`).

use bevy::prelude::*;

/// Leaf green: progress fill, completed checks, Play button.
pub const LEAF: Color = Color::srgb_u8(0xa8, 0xd6, 0x72);
/// Darker end of the progress fill gradient.
pub const LEAF_DARK: Color = Color::srgb_u8(0x6f, 0xae, 0x4c);
/// Light leaf: percent text, growth line, moss ring.
pub const LEAF_LIGHT: Color = Color::srgb_u8(0xc7, 0xe3, 0x8f);
/// Deep forest: loading backgrounds and the veil.
pub const FOREST: Color = Color::srgb_u8(0x10, 0x26, 0x1a);
/// Darkest forest: bottom of gradients, check-mark dot.
pub const FOREST_DEEP: Color = Color::srgb_u8(0x0b, 0x1b, 0x12);
/// Lightest forest: top of the "entering the world" gradient.
pub const FOREST_TOP: Color = Color::srgb_u8(0x16, 0x30, 0x1f);
/// Body text.
pub const CREAM: Color = Color::srgb_u8(0xf6, 0xf3, 0xe6);
/// Titles.
pub const CREAM_BRIGHT: Color = Color::srgb_u8(0xfb, 0xf8, 0xec);
/// Subtitle under the title.
pub const PALE_GREEN: Color = Color::srgb_u8(0xd6, 0xe8, 0xbf);
/// Secondary text (item line).
pub const SAGE: Color = Color::srgb_u8(0xb9, 0xcd, 0xb0);
/// Muted text (pending stages, version, key hints).
pub const MUTED: Color = Color::srgb_u8(0x9f, 0xb3, 0x97);
/// Text of completed stages.
pub const DONE_TEXT: Color = Color::srgb_u8(0xd9, 0xe6, 0xcf);
/// Text of the running stage.
pub const ACTIVE_TEXT: Color = Color::WHITE;
/// Running-stage spinner.
pub const ACTIVE: Color = Color::srgb_u8(0xf2, 0xc9, 0x4c);
/// Ring of a pending stage.
pub const PENDING_RING: Color = Color::srgb_u8(0x7f, 0x95, 0x7a);
/// Empty part of a progress track.
pub const TRACK: Color = Color::srgba(230.0 / 255.0, 245.0 / 255.0, 210.0 / 255.0, 0.14);
/// Frosted card background (no blur in Bevy UI).
pub const PANEL: Color = Color::srgba(18.0 / 255.0, 42.0 / 255.0, 26.0 / 255.0, 0.62);
/// Card outline.
pub const PANEL_BORDER: Color = Color::srgba(230.0 / 255.0, 245.0 / 255.0, 210.0 / 255.0, 0.26);
/// Card drop shadow.
pub const PANEL_SHADOW: Color = Color::srgba(8.0 / 255.0, 24.0 / 255.0, 12.0 / 255.0, 0.4);
/// Glow around the progress fill.
pub const LEAF_GLOW: Color = Color::srgba(168.0 / 255.0, 214.0 / 255.0, 114.0 / 255.0, 0.7);
/// Glow around the growth line.
pub const GROWTH_GLOW: Color = Color::srgba(190.0 / 255.0, 230.0 / 255.0, 130.0 / 255.0, 0.9);
/// Outline of the moss ring under the character's feet.
pub const MOSS_RING: Color = Color::srgba(199.0 / 255.0, 227.0 / 255.0, 143.0 / 255.0, 0.6);
/// Background of a key-hint chip.
pub const CHIP: Color = Color::srgba(1.0, 1.0, 1.0, 0.07);
/// Text next to a keycap.
pub const CHIP_TEXT: Color = Color::srgb_u8(0xe6, 0xef, 0xdc);
/// Keycap background.
pub const KEYCAP: Color = Color::srgb_u8(0xf3, 0xef, 0xdf);
/// Keycap text.
pub const KEYCAP_TEXT: Color = Color::srgb_u8(0x1d, 0x3a, 0x25);
/// Button at rest (menus, lobby, error panel).
pub const BUTTON: Color = Color::srgba(22.0 / 255.0, 48.0 / 255.0, 31.0 / 255.0, 0.92);
/// Button under the pointer.
pub const BUTTON_HOVER: Color = Color::srgba(36.0 / 255.0, 72.0 / 255.0, 46.0 / 255.0, 0.95);
/// Button held down.
pub const BUTTON_PRESSED: Color = LEAF_DARK;
/// Button outline.
pub const BUTTON_BORDER: Color = Color::srgba(199.0 / 255.0, 227.0 / 255.0, 143.0 / 255.0, 0.35);
/// Button label.
pub const BUTTON_TEXT: Color = CREAM_BRIGHT;
/// Text of a feature that is not there yet ("SETTINGS SOON").
pub const DISABLED_TEXT: Color = Color::srgba(159.0 / 255.0, 179.0 / 255.0, 151.0 / 255.0, 0.55);
/// The lobby pedestal under the character (3D, base colour).
pub const PEDESTAL: Color = FOREST_DEEP;
/// Error panel background.
pub const ERROR_PANEL: Color = Color::srgba(0.24, 0.08, 0.07, 0.88);
/// Error panel outline and the blocked-stage icon.
pub const ERROR_ACCENT: Color = Color::srgb(0.92, 0.47, 0.39);

/// Height of a progress track (px).
pub const TRACK_HEIGHT: f32 = 6.0;
/// Corner radius of a progress track and its fill (px).
pub const TRACK_RADIUS: f32 = 3.0;
/// Blur of the glow around the progress fill (px).
pub const FILL_GLOW_BLUR: f32 = 12.0;
