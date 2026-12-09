//! Zone presets and interior volumes (STUB, Phase 2): a region zone may name a camera preset of
//! `camera.ron` (`presets`); entering the zone blends to it. `region.ron` zones get their
//! `camera_preset` field in Phase 2; the lookups below are what the handler and the blend will use.

use bevy::prelude::*;

use crate::sdk::camera::CameraTuning;
use crate::sdk::camera::config::CameraPreset;
use crate::sdk::world::manifest::ZoneSpec;

/// Pure: the preset called `name`, or a refusal reason.
pub fn preset_for<'a>(tuning: &'a CameraTuning, name: &str) -> Result<&'a CameraPreset, String> {
    tuning.presets.get(name).ok_or_else(|| format!("unknown camera preset {name:?}"))
}

/// Pure: the first zone containing `xz` (zones are axis-aligned rectangles: centre +- half extents).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Phase 2 camera stub (Design/GAME-Camera.md): zone presets land with region zones")
)]
pub fn zone_at(zones: &[ZoneSpec], xz: Vec2) -> Option<&ZoneSpec> {
    zones.iter().find(|zone| {
        let [cx, cz] = zone.center;
        let [hx, hz] = zone.half_extents;
        (xz.x - cx).abs() <= hx && (xz.y - cz).abs() <= hz
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::world::test_support::test_region;

    #[test]
    fn preset_lookup() {
        let tuning = CameraTuning::fallback();
        assert!(preset_for(&tuning, "lab_interior").is_ok());
        assert_eq!(preset_for(&tuning, "attic"), Err("unknown camera preset \"attic\"".to_owned()));
    }

    #[test]
    fn zone_lookup_in_the_test_region() {
        let manifest = test_region();
        let zone = manifest.zones.first().expect("the test region has zones");
        let [cx, cz] = zone.center;
        assert_eq!(zone_at(&manifest.zones, Vec2::new(cx, cz)).map(|z| &z.id), Some(&zone.id));
        assert_eq!(zone_at(&manifest.zones, Vec2::splat(1.0e6)), None);
    }
}
