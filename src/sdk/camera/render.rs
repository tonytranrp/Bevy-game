//! Render profiles: the Low / Medium / High / Ultra presets (data in `camera.ron`) and
//! [`game_camera`], the one function that builds every game camera.
//!
//! All presets: `Camera3d`, `Hdr`, tonemapping, `DepthPrepass`, `Msaa::Off` (post-process
//! anti-aliasing only; TAA requires it). A profile is applied by inserting [`GameRenderProfile`]:
//! the [`apply_render_profile`] observer removes every optional part and inserts the ones the preset
//! asks for, so switching at runtime is "insert another `GameRenderProfile`".
//!
//! `TemporalAntiAliasing` brings `DepthPrepass` + `MotionVectorPrepass` (+ jitter, mip bias) with it
//! (`bevy_anti_alias` 0.20.1). Its history is reset on every camera cut ([`reset_taa_history`]).
//! Particles (`bevy_hanabi` 0.20) write no motion vectors, so under TAA they would ghost: Phase 2
//! renders them after TAA or uses the SMAA preset (see `Design/GAME-Camera.md` s7).

use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::smaa::Smaa;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::camera::Hdr;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::ContactShadows;
use bevy::post_process::bloom::Bloom;
use bevy::post_process::motion_blur::MotionBlur;
use bevy::prelude::*;
use bevy::render::camera::{MipBias, TemporalJitter};
use bevy::render::occlusion_culling::OcclusionCulling;
use bevy::render::view::Msaa;
use serde::{Deserialize, Serialize};

use super::layers::DEFAULT_RENDER_LAYER;

/// The four graphics presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Reflect)]
pub enum RenderProfileKind {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl RenderProfileKind {
    /// All presets, cheapest first.
    #[cfg(any(test, feature = "dev"))]
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    /// Parses a preset name (any case): "low", "Medium", ...
    #[cfg(any(test, feature = "dev"))]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| format!("{kind:?}").eq_ignore_ascii_case(text.trim()))
    }
}

/// Anti-aliasing method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect)]
pub enum AntiAliasing {
    /// Temporal AA (needs motion vectors; best quality).
    Taa,
    /// Subpixel morphological AA (no history, no ghosting).
    Smaa,
    /// Fast approximate AA (cheapest).
    Fxaa,
    Off,
}

/// One graphics preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub struct RenderProfile {
    pub aa: AntiAliasing,
    /// GPU occlusion culling (needs the depth prepass, always on).
    pub occlusion_culling: bool,
    pub bloom: bool,
    /// Camera motion blur (also a comfort setting; off by default).
    pub motion_blur: bool,
    /// Screen-space contact shadows: ray-march steps (`ContactShadows::linear_steps`); 0 = off.
    pub contact_shadow_steps: u32,
    /// Directional (sun) shadow map size per cascade (power of two). The graphics profile owns the
    /// `DirectionalLightShadowMap` resource while a game camera exists (`sky.ron` sets it otherwise).
    pub shadow_map_size: u32,
}

impl RenderProfile {
    /// The preset with the player's overrides: an anti-aliasing override and the motion blur comfort
    /// switch (motion blur only if both the preset and the player want it).
    pub fn with_overrides(mut self, aa_override: Option<AntiAliasing>, motion_blur_wanted: bool) -> Self {
        if let Some(aa) = aa_override {
            self.aa = aa;
        }
        self.motion_blur = self.motion_blur && motion_blur_wanted;
        self
    }

    /// True when the camera needs the motion-vector prepass (TAA, motion blur).
    pub fn needs_motion_vectors(self) -> bool {
        self.aa == AntiAliasing::Taa || self.motion_blur
    }
}

/// The real game camera (exactly one per local player).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct GameCamera;

/// The profile a game camera renders with. Inserting it (again) applies the preset.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GameRenderProfile {
    pub kind: RenderProfileKind,
    pub profile: RenderProfile,
}

/// Every game camera: the fixed parts plus [`GameRenderProfile`] (the observer adds the rest).
pub fn game_camera(
    kind: RenderProfileKind,
    profile: &RenderProfile,
    fov_deg: f32,
    near_m: f32,
    far_m: f32,
) -> impl Bundle {
    (
        GameCamera,
        Camera3d::default(),
        Hdr,
        Tonemapping::TonyMcMapface,
        Msaa::Off,
        DepthPrepass,
        RenderLayers::layer(DEFAULT_RENDER_LAYER),
        Projection::from(PerspectiveProjection { fov: fov_deg.to_radians(), near: near_m, far: far_m, ..default() }),
        GameRenderProfile { kind, profile: *profile },
    )
}

/// Observer: (re)applies the preset of a [`GameRenderProfile`] that was inserted.
pub fn apply_render_profile(
    insert: On<Insert<GameRenderProfile>>,
    mut commands: Commands,
    profiles: Query<&GameRenderProfile>,
) {
    let entity = insert.event().entity;
    let Ok(profile) = profiles.get(entity) else { return };
    let profile = profile.profile;
    let Ok(mut camera) = commands.get_entity(entity) else { return };
    // TAA's required jitter and mip bias go too, or a leftover MipBias(-1) and a frozen jitter stay.
    camera.try_remove::<(
        TemporalAntiAliasing,
        TemporalJitter,
        MipBias,
        Smaa,
        Fxaa,
        OcclusionCulling,
        Bloom,
        MotionBlur,
        ContactShadows,
        MotionVectorPrepass,
    )>();
    camera.try_insert((Msaa::Off, DepthPrepass));
    match profile.aa {
        AntiAliasing::Taa => {
            camera.try_insert(TemporalAntiAliasing { reset: true });
        }
        AntiAliasing::Smaa => {
            camera.try_insert(Smaa::default());
        }
        AntiAliasing::Fxaa => {
            camera.try_insert(Fxaa::default());
        }
        AntiAliasing::Off => {}
    }
    if profile.needs_motion_vectors() {
        camera.try_insert(MotionVectorPrepass);
    }
    if profile.occlusion_culling {
        camera.try_insert(OcclusionCulling);
    }
    if profile.bloom {
        camera.try_insert(Bloom::NATURAL);
    }
    if profile.motion_blur {
        camera.try_insert(MotionBlur::default());
    }
    if profile.contact_shadow_steps > 0 {
        camera.try_insert(ContactShadows { linear_steps: profile.contact_shadow_steps, ..default() });
    }
}

/// Throws away the TAA history (after a cut the old frames are not representative). No-op
/// without TAA. Bevy sets `reset` back to false at the end of the frame.
pub fn reset_taa_history(taa: Option<Mut<TemporalAntiAliasing>>) {
    if let Some(mut taa) = taa {
        taa.reset = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(aa: AntiAliasing) -> RenderProfile {
        RenderProfile {
            aa,
            occlusion_culling: true,
            bloom: true,
            motion_blur: false,
            contact_shadow_steps: 0,
            shadow_map_size: 2048,
        }
    }

    #[test]
    fn parse_names() {
        assert_eq!(RenderProfileKind::parse(" ultra "), Some(RenderProfileKind::Ultra));
        assert_eq!(RenderProfileKind::parse("LOW"), Some(RenderProfileKind::Low));
        assert_eq!(RenderProfileKind::parse("epic"), None);
    }

    #[test]
    fn overrides() {
        let p = RenderProfile { motion_blur: true, ..profile(AntiAliasing::Taa) };
        let o = p.with_overrides(Some(AntiAliasing::Fxaa), false);
        assert_eq!(o.aa, AntiAliasing::Fxaa);
        assert!(!o.motion_blur, "the comfort switch wins");
        assert!(p.with_overrides(None, true).motion_blur);
        assert!(profile(AntiAliasing::Taa).needs_motion_vectors());
        assert!(!profile(AntiAliasing::Smaa).needs_motion_vectors());
    }

    fn spawn(app: &mut App, aa: AntiAliasing) -> Entity {
        app.world_mut().spawn(game_camera(RenderProfileKind::High, &profile(aa), 60.0, 0.05, 6000.0)).id()
    }

    #[test]
    fn profile_switch_changes_the_camera_components() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_observer(apply_render_profile);
        let camera = spawn(&mut app, AntiAliasing::Taa);
        app.update();
        let world = app.world();
        assert!(world.get::<TemporalAntiAliasing>(camera).is_some());
        assert!(
            world.get::<TemporalJitter>(camera).is_some() && world.get::<MipBias>(camera).is_some(),
            "TAA's required parts"
        );
        assert!(world.get::<MotionVectorPrepass>(camera).is_some(), "TAA needs motion vectors");
        assert!(world.get::<DepthPrepass>(camera).is_some());
        assert!(world.get::<OcclusionCulling>(camera).is_some() && world.get::<Bloom>(camera).is_some());
        assert_eq!(world.get::<Msaa>(camera), Some(&Msaa::Off));
        assert!(world.get::<Smaa>(camera).is_none());

        // Switch to Low-like SMAA without bloom or culling.
        let low = RenderProfile {
            aa: AntiAliasing::Smaa,
            occlusion_culling: false,
            bloom: false,
            ..profile(AntiAliasing::Smaa)
        };
        app.world_mut().entity_mut(camera).insert(GameRenderProfile { kind: RenderProfileKind::Low, profile: low });
        app.update();
        let world = app.world();
        assert!(world.get::<TemporalAntiAliasing>(camera).is_none());
        assert!(
            world.get::<TemporalJitter>(camera).is_none() && world.get::<MipBias>(camera).is_none(),
            "TAA leftovers removed"
        );
        assert!(world.get::<Smaa>(camera).is_some());
        assert!(world.get::<MotionVectorPrepass>(camera).is_none());
        assert!(world.get::<OcclusionCulling>(camera).is_none() && world.get::<Bloom>(camera).is_none());
        assert!(world.get::<DepthPrepass>(camera).is_some(), "every preset keeps the depth prepass");

        // Ultra-like: contact shadows; FXAA override.
        let ultra = RenderProfile { contact_shadow_steps: 12, ..profile(AntiAliasing::Fxaa) };
        app.world_mut().entity_mut(camera).insert(GameRenderProfile { kind: RenderProfileKind::Ultra, profile: ultra });
        app.update();
        let world = app.world();
        assert!(world.get::<Fxaa>(camera).is_some() && world.get::<Smaa>(camera).is_none());
        assert_eq!(world.get::<ContactShadows>(camera).map(|c| c.linear_steps), Some(12));
    }

    #[test]
    fn taa_reset() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_observer(apply_render_profile);
        let camera = spawn(&mut app, AntiAliasing::Taa);
        app.update();
        app.world_mut().get_mut::<TemporalAntiAliasing>(camera).expect("taa").reset = false;
        let mut taa = app.world_mut().get_mut::<TemporalAntiAliasing>(camera);
        reset_taa_history(taa.as_mut().map(|t| t.reborrow()));
        assert!(app.world().get::<TemporalAntiAliasing>(camera).expect("taa").reset);
        reset_taa_history(None);
    }
}
