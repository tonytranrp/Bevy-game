//! The sun's cascaded shadow maps from `sky.ron` (4 cascades out to ~360 m by default).
//!
//! Far terrain relies on the atmosphere and distance fog for depth (design doc 06).

use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder};

use super::config::ShadowTuning;

/// Pure: the cascade config. `ShadowTuning::validate` guarantees the builder's asserts hold;
/// the values are clamped again here so even unvalidated input cannot panic.
pub fn cascade_config(tuning: &ShadowTuning) -> CascadeShadowConfig {
    let cascades = tuning.cascades.clamp(1, 4);
    let minimum = if tuning.minimum_distance_m.is_finite() { tuning.minimum_distance_m.max(0.0) } else { 0.0 };
    let first = if tuning.first_cascade_far_bound_m.is_finite() {
        tuning.first_cascade_far_bound_m.max(minimum + 0.01)
    } else {
        minimum + 10.0
    };
    let maximum = if tuning.maximum_distance_m.is_finite() { tuning.maximum_distance_m.max(first) } else { first };
    let overlap = if tuning.overlap_proportion.is_finite() { tuning.overlap_proportion.clamp(0.0, 0.95) } else { 0.2 };
    CascadeShadowConfigBuilder {
        num_cascades: cascades,
        minimum_distance: minimum,
        maximum_distance: maximum.max(minimum + 0.02),
        first_cascade_far_bound: first,
        overlap_proportion: overlap,
    }
    .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::sky::config::SkyTuning;

    #[test]
    fn cascades_from_tuning() {
        let tuning = SkyTuning::parse(SkyTuning::embedded_text()).expect("valid");
        let config = cascade_config(&tuning.shadows);
        assert_eq!(config.bounds.len(), 4);
        assert!((config.bounds[0] - tuning.shadows.first_cascade_far_bound_m).abs() < 1e-3);
        assert!((config.bounds[3] - tuning.shadows.maximum_distance_m).abs() < 1e-2);
        assert!(config.bounds.windows(2).all(|pair| pair[1] > pair[0]));

        // Garbage in, no panic out.
        let broken = ShadowTuning {
            cascades: 0,
            minimum_distance_m: f32::NAN,
            first_cascade_far_bound_m: -3.0,
            maximum_distance_m: f32::INFINITY,
            overlap_proportion: 7.0,
            map_size: 3,
        };
        let config = cascade_config(&broken);
        assert_eq!(config.bounds.len(), 1);
    }
}
