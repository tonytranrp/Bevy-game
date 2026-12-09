//! A tool-side mirror of the region manifest (`assets/Regions/<Region>/region.ron`, game schema
//! `src/sdk/world/manifest.rs`): only the positioned things the terrain must serve. Unknown fields are
//! ignored, so the game can grow the schema without breaking the tool.

use serde::Deserialize;

use crate::BakeError;

#[derive(Debug, Clone, Deserialize)]
struct Positioned {
    id: String,
    position: (f32, f32, f32),
}

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    #[serde(default)]
    teleport_points: Vec<Positioned>,
    #[serde(default)]
    energy_sites: Vec<Positioned>,
    #[serde(default)]
    resource_nodes: Vec<Positioned>,
    #[serde(default)]
    stations: Vec<Positioned>,
}

/// What a manifest position is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    TeleportPoint,
    EnergySite,
    ResourceNode,
    Station,
}

/// One manifest position.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub id: String,
    pub kind: Kind,
    /// (x, y, z) in metres.
    pub position: [f32; 3],
}

/// Every positioned entry of a manifest, in file order by kind.
pub fn targets(text: &str) -> Result<Vec<Target>, BakeError> {
    let manifest: Manifest =
        ron::from_str(text).map_err(|error| BakeError::Layout(format!("region manifest: {error}")))?;
    let mut out = Vec::new();
    for (list, kind) in [
        (manifest.teleport_points, Kind::TeleportPoint),
        (manifest.energy_sites, Kind::EnergySite),
        (manifest.resource_nodes, Kind::ResourceNode),
        (manifest.stations, Kind::Station),
    ] {
        out.extend(list.into_iter().map(|item| Target {
            id: item.id,
            kind,
            position: [item.position.0, item.position.1, item.position.2],
        }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_verdant_valley_manifest() {
        let path = crate::assets_dir().join("Regions/VerdantValley/region.ron");
        let text = std::fs::read_to_string(path).expect("region.ron");
        let targets = targets(&text).expect("parse");
        assert!(targets.iter().any(|t| t.id == "home_base" && t.kind == Kind::TeleportPoint));
        assert!(targets.iter().any(|t| t.id == "verdant_dam" && t.kind == Kind::EnergySite));
        assert!(targets.iter().filter(|t| t.kind == Kind::Station).count() >= 4);
    }
}
