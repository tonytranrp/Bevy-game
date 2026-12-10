//! What a terrain build waits for before it starts, and the per-chunk LOD ranges (computed on a task).
//!
//! - Textures: a material with a `Some(image)` that is not on the GPU never prepares, and every chunk using it is
//!   not drawn (Bevy's `AsBindGroup` retries forever). So the build waits until each texture of the descriptor
//!   is loaded; a texture that fails is dropped (splat maps -> the procedural height/slope bands, arrays -> flat
//!   layer colours) with a `warn!` and [`TerrainTextureFallback`] on the root (the scene shows a toast).
//! - LOD ranges: with a screen-error target each chunk's hand-over distances come from its measured LOD errors
//!   (millions of samples for a big region), so they are computed on the async compute pool, not in the system.
//!   The distance to the chunk's nearest point uses its 3D half diagonal (horizontal half diagonal and half the
//!   chunk's relief).

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;

use super::chunk::{chunk_lod_distances, lod_ranges};
use super::config::{LOD_COUNT, ScreenErrorTuning};
use super::heightmap::Heightmap;
use super::material::TerrainTextures;
use crate::utils::math::cast::u32_to_f32;
use crate::utils::math::heightfield::{ChunkLayout, lod_interior_error_quantile};

/// On a terrain root whose textures partly failed: which ones were dropped (for a player toast).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct TerrainTextureFallback(pub Vec<String>);

/// Where one texture stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureState {
    Ready,
    Loading,
    Failed,
}

/// The state of `handle`: in `Assets<Image>` = ready; failed (or unknown to both the asset server and the
/// image assets) = failed; anything else = still loading.
pub fn texture_state(server: &AssetServer, images: Option<&Assets<Image>>, handle: &Handle<Image>) -> TextureState {
    if images.is_some_and(|images| images.contains(handle.id())) {
        return TextureState::Ready;
    }
    match server.get_load_state(handle.id()) {
        Some(LoadState::Failed(_)) | None => TextureState::Failed,
        Some(LoadState::Loaded) => TextureState::Ready,
        Some(LoadState::NotLoaded | LoadState::Loading) => TextureState::Loading,
    }
}

/// Pure: the textures to build with, and the names of the dropped ones; `None` while any is still loading.
/// A failed splat map drops both (the shader reads them as a pair).
pub fn settle_textures(
    textures: &TerrainTextures,
    state_of: impl Fn(&Handle<Image>) -> TextureState,
) -> Option<(TerrainTextures, Vec<String>)> {
    let state = |slot: &Option<Handle<Image>>| slot.as_ref().map_or(TextureState::Ready, &state_of);
    let splats = textures.splat_maps.iter().map(state).collect::<Vec<_>>();
    let arrays = [("albedo", &textures.albedo), ("normal", &textures.normal), ("orm", &textures.orm)];
    let array_states = arrays.map(|(name, slot)| (name, state(slot)));
    if splats.contains(&TextureState::Loading) || array_states.iter().any(|(_, s)| *s == TextureState::Loading) {
        return None;
    }
    let mut settled = textures.clone();
    let mut dropped = Vec::new();
    if splats.contains(&TextureState::Failed) {
        settled.splat_maps = [None, None];
        dropped.push("splat maps".to_owned());
    }
    for (name, state) in array_states {
        if state == TextureState::Failed {
            match name {
                "albedo" => settled.albedo = None,
                "normal" => settled.normal = None,
                _ => settled.orm = None,
            }
            dropped.push(format!("{name} array"));
        }
    }
    Some((settled, dropped))
}

/// Pure: lowest and highest height of the chunk starting at sample `first` (`cells` cells per side).
pub fn chunk_relief(heights: &[f32], samples: u32, first: (u32, u32), cells: u32) -> (f32, f32) {
    let (c0, r0) = first;
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for row in r0..=(r0 + cells).min(samples.saturating_sub(1)) {
        let start = usize::try_from(u64::from(row) * u64::from(samples) + u64::from(c0)).unwrap_or(usize::MAX);
        let len = usize::try_from(cells + 1).unwrap_or(0);
        for &height in heights.iter().skip(start).take(len) {
            low = low.min(height);
            high = high.max(height);
        }
    }
    if low.is_finite() { (low, high) } else { (0.0, 0.0) }
}

/// Every chunk's LOD ranges: fixed distances, or per chunk from its errors and the screen-error target.
/// Heavy with a target (run it on a task).
pub fn chunk_ranges(
    map: &Heightmap,
    layout: ChunkLayout,
    strides: [u32; LOD_COUNT],
    target: Option<ScreenErrorTuning>,
    fixed: [f32; LOD_COUNT - 1],
    margin: f32,
) -> HashMap<UVec2, [VisibilityRange; LOD_COUNT]> {
    let mut ranges = HashMap::new();
    for index in 0..layout.chunk_count() {
        let Some((cx, cz)) = layout.chunk_coord(index) else { continue };
        let distances = match &target {
            Some(target) => {
                let first = layout.chunk_first_sample(cx, cz);
                let errors: [f32; LOD_COUNT - 1] = std::array::from_fn(|level| {
                    let stride = strides.get(level + 1).copied().unwrap_or(1);
                    let (cells, q) = (layout.chunk_cells, target.error_quantile);
                    lod_interior_error_quantile(map.heights(), map.samples(), first, cells, stride, q)
                });
                let horizontal = u32_to_f32(layout.chunk_cells) * map.spacing() * std::f32::consts::FRAC_1_SQRT_2;
                let (low, high) = chunk_relief(map.heights(), map.samples(), first, layout.chunk_cells);
                let half_diagonal = horizontal.hypot((high - low) * 0.5);
                chunk_lod_distances(errors, target, margin, half_diagonal)
            }
            None => fixed,
        };
        ranges.insert(UVec2::new(cx, cz), lod_ranges(distances, margin));
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handle(index: u128) -> Handle<Image> {
        Handle::Uuid(bevy::asset::uuid::Uuid::from_u128(index), std::marker::PhantomData)
    }

    #[test]
    fn textures_wait_while_loading_and_drop_what_failed() {
        let textures = TerrainTextures {
            splat_maps: [Some(handle(1)), Some(handle(2))],
            albedo: Some(handle(3)),
            normal: None,
            orm: Some(handle(4)),
        };
        let states = |loading: u128, failed: &[u128]| {
            let failed = failed.to_vec();
            move |h: &Handle<Image>| {
                let id = match h {
                    Handle::Uuid(uuid, _) => uuid.as_u128(),
                    Handle::Strong(_) => 0,
                };
                if id == loading {
                    TextureState::Loading
                } else if failed.contains(&id) {
                    TextureState::Failed
                } else {
                    TextureState::Ready
                }
            }
        };
        assert!(settle_textures(&textures, states(2, &[])).is_none(), "waits for every texture");
        let (all, dropped) = settle_textures(&textures, states(0, &[])).expect("all ready");
        assert_eq!((all, dropped.len()), (textures.clone(), 0));
        let (settled, dropped) = settle_textures(&textures, states(0, &[2, 4])).expect("settled");
        assert_eq!(settled.splat_maps, [None, None], "one failed splat map drops both (procedural bands)");
        assert_eq!(settled.albedo, textures.albedo);
        assert_eq!(settled.orm, None);
        assert_eq!(dropped, ["splat maps", "orm array"]);
    }

    #[test]
    fn relief_covers_the_chunk_only() {
        // 5 x 5 samples, chunk of 2 cells at (2, 2): samples 2..=4 of rows 2..=4.
        let heights: Vec<f32> = (0..25u8).map(f32::from).collect();
        assert_eq!(chunk_relief(&heights, 5, (2, 2), 2), (12.0, 24.0));
        assert_eq!(chunk_relief(&heights, 5, (0, 0), 2), (0.0, 12.0));
    }
}
