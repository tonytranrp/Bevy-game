//! Render layers. The first-person view-model layer (1) was removed with the first-person rig
//! (2026-12-04): the third-person camera draws everything on the world layer.

/// The world: every entity without a `RenderLayers` component, drawn by the game camera.
pub const DEFAULT_RENDER_LAYER: usize = 0;
