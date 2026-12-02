//! Render layers.

/// Used implicitly by every entity without a `RenderLayers` component:
/// the world, rendered by the world-model camera.
pub const DEFAULT_RENDER_LAYER: usize = 0;

/// The first-person view model (the player's own arm), rendered by its own
/// camera with a fixed FOV so changing the world FOV never distorts it.
pub const VIEW_MODEL_RENDER_LAYER: usize = 1;
