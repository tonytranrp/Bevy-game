//! Foliage: grass on terrain heightmaps on `bevy_grass` 0.20 ([`grass`]: `GrassCover` -> a `GrassField` over the
//! terrain with the region's density mask; look and tier in `assets/config/foliage.ron`). Planned: instanced
//! trees / rocks / plants from per-chunk scatter lists (`assets/Regions/<Region>/foliage/<chunk>.ron`), tree LODs
//! + impostors, WESL wind sway. See `Design/Environment Design/06_tech_plan.md` and `07`.

pub mod grass;

use bevy::prelude::*;
use bevy::render::RenderApp;

use crate::sdk::assets::embedded::{EmbeddedConfig, install_config, parse_ron};
use grass::FoliageTuning;

const FOLIAGE_RON: &str = include_str!("../../../assets/config/foliage.ron");

/// Why the foliage tuning was rejected.
#[derive(Debug, Clone, PartialEq)]
pub struct FoliageTuningError(pub String);

impl std::fmt::Display for FoliageTuningError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "foliage tuning: {}", self.0)
    }
}

/// Present when the embedded file is invalid (no grass is spawned).
#[derive(Resource, Debug, Clone)]
pub struct FoliageTuningInvalid(
    #[expect(dead_code, reason = "read by the debug inspector and tests; the error is also logged")]
    pub  FoliageTuningError,
);

impl EmbeddedConfig for FoliageTuning {
    const CONFIG_NAME: &'static str = "foliage tuning";
    type Error = FoliageTuningError;
    type ErrorResource = FoliageTuningInvalid;

    fn config_text() -> &'static str {
        FOLIAGE_RON
    }

    fn parse_config(text: &str) -> Result<Self, FoliageTuningError> {
        let tuning: Self = parse_ron(text).map_err(FoliageTuningError)?;
        tuning.validate().map_err(FoliageTuningError)?;
        Ok(tuning)
    }

    fn config_fallback() -> Option<Self> {
        None
    }

    fn error_resource(error: FoliageTuningError) -> FoliageTuningInvalid {
        FoliageTuningInvalid(error)
    }
}

/// Tuning, `bevy_grass` (with the renderer only) and the grass builder.
pub struct FoliagePlugin;

impl Plugin for FoliagePlugin {
    fn build(&self, app: &mut App) {
        install_config::<FoliageTuning>(app);
        if app.get_sub_app(RenderApp).is_none() {
            return;
        }
        app.add_plugins(bevy_grass::prelude::GrassPlugins);
        if let Some(tier) = app.world().get_resource::<FoliageTuning>().map(|tuning| tuning.tier) {
            app.insert_resource(tier.settings());
        }
        app.add_systems(Update, grass::build_grass).add_observer(follow_the_sun);
    }
}

/// Grass follows the sky's sun, not the moon (`bevy_grass` otherwise takes the first shadow-casting light).
fn follow_the_sun(add: On<Add<crate::sdk::sky::sun::Sun>>, mut commands: Commands) {
    commands.entity(add.event().entity).insert(bevy_grass::prelude::GrassSun);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::assert_embedded_is_valid;

    #[test]
    fn embedded_tuning_names_a_real_preset() {
        let tuning = assert_embedded_is_valid::<FoliageTuning>();
        assert!(bevy_grass::prelude::GrassStyle::preset(&tuning.grass_preset).is_some());
        let bad = FoliageTuning { grass_preset: "NOT_A_PRESET".into(), ..tuning };
        assert!(bad.validate().is_err());
    }
}
