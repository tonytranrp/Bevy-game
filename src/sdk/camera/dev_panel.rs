//! `--features dev` only: the camera tuning panel (egui). Shown while the game is paused (the cursor is
//! free then). Every value of `camera.ron` and of the player's camera settings, the live camera's state,
//! and "Save to RON" (writes `assets/config/camera.ron` atomically; the live reload then reads it back).
//! Edits apply at once when the result is valid; an invalid edit is shown and not applied.
//!
//! The game camera must carry `PrimaryEguiContext` (`scene/camera/dev/panel.rs` adds it): egui only
//! creates a primary context automatically for the first camera ever spawned (the front-end camera).

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, egui};

pub use bevy_egui::PrimaryEguiContext;

use super::config::{CameraTuning, InteractionShot, MinMax, RangeDefault};
use super::dev_reload::{save_tuning, source_path};
use super::modes::ShoulderSide;
use super::render::{AntiAliasing, RenderProfile, RenderProfileKind};
use super::{CameraBrain, VirtualCamera};
use crate::sdk::schedule::GameState;
use crate::sdk::settings::CameraSettings;

/// Panel messages (last save / validation result).
#[derive(Resource, Debug, Default, Clone)]
struct PanelStatus(String);

/// Adds egui (no automatic primary context) and the panel.
pub fn plugin(app: &mut App) {
    if !app.is_plugin_added::<EguiPlugin>() {
        app.add_plugins(EguiPlugin::default());
    }
    app.insert_resource(EguiGlobalSettings { auto_create_primary_context: false, ..default() })
        .init_resource::<PanelStatus>()
        .add_systems(EguiPrimaryContextPass, camera_panel.run_if(in_state(GameState::Paused)));
}

fn num(ui: &mut egui::Ui, label: &str, value: &mut f32, speed: f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(speed));
    });
}

fn range_default(ui: &mut egui::Ui, label: &str, range: &mut RangeDefault) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(&mut range.min).speed(0.05).prefix("min "));
        ui.add(egui::DragValue::new(&mut range.default).speed(0.05).prefix("default "));
        ui.add(egui::DragValue::new(&mut range.max).speed(0.05).prefix("max "));
    });
}

fn min_max(ui: &mut egui::Ui, label: &str, range: &mut MinMax) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(&mut range.min).speed(0.5).prefix("min "));
        ui.add(egui::DragValue::new(&mut range.max).speed(0.5).prefix("max "));
    });
}

fn profile_ui(ui: &mut egui::Ui, label: &str, profile: &mut RenderProfile) {
    ui.collapsing(label, |ui| {
        egui::ComboBox::from_id_salt(label).selected_text(format!("{:?}", profile.aa)).show_ui(ui, |ui| {
            for aa in [AntiAliasing::Taa, AntiAliasing::Smaa, AntiAliasing::Fxaa, AntiAliasing::Off] {
                ui.selectable_value(&mut profile.aa, aa, format!("{aa:?}"));
            }
        });
        ui.checkbox(&mut profile.occlusion_culling, "occlusion culling");
        ui.checkbox(&mut profile.bloom, "bloom");
        ui.checkbox(&mut profile.motion_blur, "motion blur");
        ui.horizontal(|ui| {
            ui.label("contact shadow steps");
            ui.add(egui::DragValue::new(&mut profile.contact_shadow_steps).range(0..=64));
        });
        ui.horizontal(|ui| {
            ui.label("shadow map size");
            ui.add(egui::DragValue::new(&mut profile.shadow_map_size).range(256..=8192));
        });
    });
}

fn tuning_ui(ui: &mut egui::Ui, t: &mut CameraTuning) {
    ui.collapsing("look", |ui| {
        num(ui, "sensitivity x (rad/px)", &mut t.look.sensitivity_x, 0.0001);
        num(ui, "sensitivity y (rad/px)", &mut t.look.sensitivity_y, 0.0001);
        ui.checkbox(&mut t.look.invert_y, "invert y");
    });
    ui.collapsing("orbit", |ui| {
        let o = &mut t.orbit;
        num(ui, "pivot height (m)", &mut o.pivot_height_m, 0.01);
        num(ui, "shoulder offset (m)", &mut o.shoulder_offset_m, 0.01);
        range_default(ui, "distance (m)", &mut o.distance_m);
        min_max(ui, "pitch (deg)", &mut o.pitch_deg);
        num(ui, "zoom step (m)", &mut o.zoom_step_m, 0.01);
        num(ui, "start pitch (deg)", &mut o.start_pitch_deg, 0.5);
        num(ui, "recenter after (s)", &mut o.recenter_after_s, 0.05);
        num(ui, "recenter half-life (s)", &mut o.recenter_half_life_s, 0.01);
        num(ui, "recenter max rate (deg/s)", &mut o.recenter_max_rate_deg_s, 1.0);
        num(ui, "recenter max input (deg)", &mut o.recenter_max_input_deg, 1.0);
        num(ui, "recenter done (deg)", &mut o.recenter_done_deg, 0.05);
        num(ui, "position half-life (s)", &mut o.smoothing.position_half_life_s, 0.005);
        num(ui, "rotation half-life (s)", &mut o.smoothing.rotation_half_life_s, 0.005);
        num(ui, "distance half-life (s)", &mut o.smoothing.distance_half_life_s, 0.005);
        num(ui, "dead zone (m)", &mut o.smoothing.dead_zone_m, 0.005);
    });
    ui.collapsing("aim", |ui| {
        let a = &mut t.aim;
        num(ui, "distance (m)", &mut a.distance_m, 0.01);
        num(ui, "fov scale", &mut a.fov_scale, 0.01);
        num(ui, "shoulder offset (m)", &mut a.shoulder_offset_m, 0.01);
        num(ui, "pivot height (m)", &mut a.pivot_height_m, 0.01);
        num(ui, "blend (s)", &mut a.blend_s, 0.01);
        num(ui, "max range (m)", &mut a.max_range_m, 1.0);
    });
    ui.collapsing("fov", |ui| {
        let f = &mut t.fov;
        num(ui, "default (deg)", &mut f.default_deg, 0.5);
        num(ui, "min (deg)", &mut f.min_deg, 0.5);
        num(ui, "max (deg)", &mut f.max_deg, 0.5);
        num(ui, "sprint kick (deg)", &mut f.sprint_kick_deg, 0.1);
        num(ui, "kick half-life (s)", &mut f.kick_half_life_s, 0.01);
        num(ui, "kick fall half-life (s)", &mut f.kick_fall_half_life_s, 0.01);
    });
    ui.collapsing("collision", |ui| {
        let c = &mut t.collision;
        num(ui, "radius (m)", &mut c.radius_m, 0.01);
        num(ui, "pull-in half-life (s)", &mut c.pull_in_half_life_s, 0.005);
        num(ui, "ease-out half-life (s)", &mut c.ease_out_half_life_s, 0.01);
        num(ui, "near limit (m)", &mut c.near_limit_m, 0.01);
        num(ui, "hysteresis (m)", &mut c.hysteresis_m, 0.005);
        num(ui, "obstructed report (m)", &mut c.obstructed_report_m, 0.01);
        num(ui, "target radius (m)", &mut c.target_radius_m, 0.01);
        num(ui, "target height (m)", &mut c.target_height_m, 0.01);
        num(ui, "terrain margin (m)", &mut c.terrain_margin_m, 0.01);
    });
    tuning_ui_more(ui, t);
}

/// The effects, Phase 2 numbers, misc and profiles.
fn tuning_ui_more(ui: &mut egui::Ui, t: &mut CameraTuning) {
    ui.collapsing("effects", |ui| {
        num(ui, "self fade start (m)", &mut t.self_fade.start_m, 0.01);
        num(ui, "self fade end (m)", &mut t.self_fade.end_m, 0.01);
        num(ui, "shake max angle (deg)", &mut t.shake.max_angle_deg, 0.05);
        num(ui, "shake max offset (m)", &mut t.shake.max_offset_m, 0.005);
        num(ui, "shake decay (/s)", &mut t.shake.decay_per_s, 0.05);
        num(ui, "shake frequency (Hz)", &mut t.shake.frequency_hz, 0.5);
        num(ui, "impulse half-life (s)", &mut t.shake.impulse_half_life_s, 0.01);
        num(ui, "wind max angle (deg)", &mut t.wind.max_angle_deg, 0.01);
        num(ui, "wind frequency (Hz)", &mut t.wind.frequency_hz, 0.01);
        num(ui, "wind full speed (m/s)", &mut t.wind.full_speed_mps, 0.5);
    });
    ui.collapsing("phase 2 modes", |ui| {
        num(ui, "traversal distance add (m)", &mut t.traversal.distance_add_m, 0.01);
        num(ui, "traversal swing (deg)", &mut t.traversal.swing_deg, 0.5);
        num(ui, "traversal override hold (s)", &mut t.traversal.override_hold_s, 0.05);
        ui.checkbox(&mut t.framing.enabled, "framing on");
        num(ui, "framing radius (m)", &mut t.framing.radius_m, 0.1);
        num(ui, "framing max pivot shift (m)", &mut t.framing.max_pivot_shift_m, 0.01);
        num(ui, "framing max distance add (m)", &mut t.framing.max_distance_add_m, 0.01);
        num(ui, "look-ahead lead (s)", &mut t.look_ahead.lead_s, 0.01);
        num(ui, "look-ahead max (m)", &mut t.look_ahead.max_m, 0.01);
        num(ui, "look-ahead min speed (m/s)", &mut t.look_ahead.min_speed_mps, 0.05);
        num(ui, "interior blend (s)", &mut t.interior.blend_s, 0.01);
        for (name, shot) in &mut t.interactions {
            match shot {
                InteractionShot::PushIn { distance_m, fov_deg, duration_s } => {
                    num(ui, &format!("{name}: push-in distance (m)"), distance_m, 0.01);
                    num(ui, &format!("{name}: push-in fov (deg)"), fov_deg, 0.5);
                    num(ui, &format!("{name}: push-in duration (s)"), duration_s, 0.01);
                }
                InteractionShot::Inspect { distance_m } => {
                    num(ui, &format!("{name}: inspect distance (m)"), distance_m, 0.01);
                }
            }
        }
        for (name, preset) in &mut t.presets {
            num(ui, &format!("preset {name}: distance (m)"), &mut preset.distance_m, 0.01);
            num(ui, &format!("preset {name}: pivot height (m)"), &mut preset.pivot_height_m, 0.01);
        }
        num(ui, "photo max distance (m)", &mut t.photo.max_distance_m, 0.1);
        min_max(ui, "photo fov (deg)", &mut t.photo.fov_deg);
    });
    ui.collapsing("misc", |ui| {
        num(ui, "facing turn rate (deg/s)", &mut t.facing.turn_rate_deg_s, 5.0);
        num(ui, "dev free speed (m/s)", &mut t.dev_free.speed_mps, 0.5);
        num(ui, "dev free sprint x", &mut t.dev_free.sprint_multiplier, 0.1);
        num(ui, "blend default (s)", &mut t.blends.default_s, 0.01);
        num(ui, "cut settle (s)", &mut t.blends.cut_settle_s, 0.01);
        num(ui, "near plane (m)", &mut t.lens.near_m, 0.005);
        num(ui, "far plane (m)", &mut t.lens.far_m, 50.0);
        num(ui, "reload poll (s)", &mut t.dev.reload_poll_s, 0.05);
        for spot in &mut t.spots {
            ui.label(format!("spot {}: {:?} yaw {} pitch {}", spot.name, spot.position, spot.yaw_deg, spot.pitch_deg));
        }
    });
    ui.collapsing("render profiles", |ui| {
        profile_ui(ui, "low", &mut t.profiles.low);
        profile_ui(ui, "medium", &mut t.profiles.medium);
        profile_ui(ui, "high", &mut t.profiles.high);
        profile_ui(ui, "ultra", &mut t.profiles.ultra);
    });
}

fn settings_ui(ui: &mut egui::Ui, s: &mut CameraSettings) {
    num(ui, "sensitivity x", &mut s.look.sensitivity_x, 0.0001);
    num(ui, "sensitivity y", &mut s.look.sensitivity_y, 0.0001);
    ui.checkbox(&mut s.look.invert_y, "invert y");
    ui.checkbox(&mut s.look.smoothing, "look smoothing");
    num(ui, "fov (deg)", &mut s.view.fov_deg, 0.5);
    num(ui, "default distance (m)", &mut s.view.default_distance_m, 0.05);
    egui::ComboBox::from_id_salt("shoulder").selected_text(format!("{:?}", s.view.shoulder)).show_ui(ui, |ui| {
        for side in [ShoulderSide::Left, ShoulderSide::Centre, ShoulderSide::Right] {
            ui.selectable_value(&mut s.view.shoulder, side, format!("{side:?}"));
        }
    });
    ui.checkbox(&mut s.view.auto_recenter, "auto recenter");
    num(ui, "shake strength (0..1)", &mut s.comfort.shake_strength, 0.01);
    ui.checkbox(&mut s.comfort.fov_effects, "FOV effects");
    ui.checkbox(&mut s.comfort.motion_blur, "motion blur");
    ui.checkbox(&mut s.comfort.wind_sway, "wind sway");
    egui::ComboBox::from_id_salt("profile").selected_text(format!("{:?}", s.graphics.profile)).show_ui(ui, |ui| {
        for kind in RenderProfileKind::ALL {
            ui.selectable_value(&mut s.graphics.profile, kind, format!("{kind:?}"));
        }
    });
}

fn camera_panel(
    mut contexts: EguiContexts,
    mut tuning: ResMut<CameraTuning>,
    mut settings: ResMut<CameraSettings>,
    mut status: ResMut<PanelStatus>,
    brains: Query<&CameraBrain>,
    cameras: Query<&VirtualCamera>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut edited = tuning.clone();
    let mut edited_settings = *settings;
    egui::Window::new("Camera (dev)").default_open(true).vscroll(true).show(ctx, |ui| {
        for brain in &brains {
            let live = brain.live.and_then(|e| cameras.get(e).ok()).and_then(|c| c.step);
            ui.label(format!("live: {:?}", brain.live_kind));
            if let Some(step) = live {
                ui.label(format!(
                    "boom {:.2} m, pulled in {:.2} m, fov {:.1}",
                    step.frame.distance_m, step.pulled_in_m, step.pose.fov_deg
                ));
            }
        }
        ui.separator();
        ui.heading("Player settings");
        settings_ui(ui, &mut edited_settings);
        ui.separator();
        ui.heading("camera.ron");
        tuning_ui(ui, &mut edited);
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Save to RON").clicked() {
                status.0 = match save_tuning(&edited, &source_path()) {
                    Ok(()) => format!("saved {}", source_path().display()),
                    Err(error) => format!("not saved: {error}"),
                };
            }
        });
        ui.label(status.0.as_str());
    });
    if edited != *tuning {
        let errors = super::validate::validate(&edited);
        if errors.is_empty() {
            *tuning = edited;
        } else {
            status.0 = format!("invalid edit, not applied: {}", crate::sdk::world::validate::DataErrors(errors));
        }
    }
    if edited_settings != *settings {
        *settings = edited_settings;
    }
    Ok(())
}
