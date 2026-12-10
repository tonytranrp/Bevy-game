//! The LOD spec (RON): which levels to build and how hard to simplify each. The Sentinel's lives in
//! `assets/Rig/export/lod/lod_spec.ron`; the generic `lod` command builds one from its flags.

use serde::{Deserialize, Serialize};

use crate::LodError;

/// One output level (a mesh named `name` in the output file).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelSpec {
    /// Mesh / node / scene name in the output, e.g. `LOD1`.
    pub name: String,
    /// Wanted fraction of the source triangles (1.0 = no simplification, only merge + optimise).
    pub ratio: f32,
    /// Largest allowed geometric error in metres (bind space). Simplification stops at whichever of `ratio`
    /// and `max_error_m` comes first, so small parts are never crushed to reach the ratio.
    pub max_error_m: f32,
    /// Allow collapses across attribute seams (UV / normal discontinuities), weighed by the attribute error.
    /// Needed on fragmented exports (the Sentinel has ~1.3 vertices per triangle: almost every vertex is on a
    /// UV seam, and seam-preserving simplification stalls near 50 %). Costs some texture accuracy.
    #[serde(default)]
    pub permissive: bool,
    /// Override of the spec's `lock_borders` for this level (far levels can let part outlines move).
    #[serde(default)]
    pub lock_borders: Option<bool>,
    /// Multiplies the spec's normal / UV weights for this level (far levels care less about shading).
    #[serde(default = "one")]
    pub attribute_scale: f32,
    /// Let small disconnected parts vanish once they are under the error (far levels: bolts, rivets).
    #[serde(default)]
    pub prune: bool,
}

fn one() -> f32 {
    1.0
}

/// The shadow proxy: depth-only, so it keeps positions and skinning and drops every other attribute.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShadowSpec {
    pub name: String,
    pub ratio: f32,
    pub max_error_m: f32,
    /// Keep `NORMAL` (some renderers need it in the depth pass; Bevy's shadow pass does not, but a normal
    /// prepass would).
    pub keep_normals: bool,
    /// Use meshoptimizer's sloppy simplifier (vertex clustering): reaches any triangle count, ignores topology
    /// (fine for a shadow caster; small parts merge into blobs instead of keeping a floor of triangles each).
    #[serde(default)]
    pub sloppy: bool,
}

/// The whole spec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LodSpec {
    /// Input glb, relative to the workspace root.
    pub source: String,
    /// Output glb, relative to the workspace root.
    pub output: String,
    /// Levels in increasing distance order.
    pub levels: Vec<LevelSpec>,
    pub shadow: Option<ShadowSpec>,
    /// Merge primitives that share a material (after de-duplicating identical materials) into one
    /// primitive per material and level. Rigid bone-parented parts become one-joint skinned parts.
    pub merge: bool,
    /// Copy the source animations into the output (lets viewers play clips on the LODs; ~1 MB).
    pub keep_animations: bool,
    /// Keep each part's open border edges fixed, so parts that meet keep meeting.
    pub lock_borders: bool,
    /// Weight of the normal difference in the simplification error (0 = geometry only).
    pub normal_weight: f32,
    /// Weight of the UV difference in the simplification error.
    pub uv_weight: f32,
}

impl LodSpec {
    /// Checks the numbers (every ratio in (0, 1], errors finite and >= 0, unique names).
    pub fn validate(&self) -> Result<(), LodError> {
        let mut problems = Vec::new();
        if self.levels.is_empty() {
            problems.push("no levels".to_owned());
        }
        let mut names: Vec<&str> = self.levels.iter().map(|level| level.name.as_str()).collect();
        for level in &self.levels {
            check_level(&level.name, level.ratio, level.max_error_m, &mut problems);
            if !(level.attribute_scale.is_finite() && level.attribute_scale >= 0.0) {
                problems
                    .push(format!("{}: attribute_scale {} must be finite and >= 0", level.name, level.attribute_scale));
            }
        }
        if let Some(shadow) = &self.shadow {
            check_level(&shadow.name, shadow.ratio, shadow.max_error_m, &mut problems);
            names.push(&shadow.name);
        }
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        if names.len() != count {
            problems.push("level names must be unique".to_owned());
        }
        for (label, weight) in [("normal_weight", self.normal_weight), ("uv_weight", self.uv_weight)] {
            if !(weight.is_finite() && weight >= 0.0) {
                problems.push(format!("{label} {weight} must be finite and >= 0"));
            }
        }
        if problems.is_empty() { Ok(()) } else { Err(LodError::Spec(problems.join("; "))) }
    }

    /// Parses and validates RON text.
    pub fn from_ron(text: &str) -> Result<Self, LodError> {
        let spec: Self = ron::from_str(text).map_err(|error| LodError::Spec(error.to_string()))?;
        spec.validate()?;
        Ok(spec)
    }
}

fn check_level(name: &str, ratio: f32, max_error_m: f32, problems: &mut Vec<String>) {
    let valid_name = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid_name {
        problems.push(format!("level name {name:?} must be non-empty ASCII letters, digits or _"));
    }
    if !(ratio > 0.0 && ratio <= 1.0) {
        problems.push(format!("{name}: ratio {ratio} must be in (0, 1]"));
    }
    if !(max_error_m.is_finite() && max_error_m >= 0.0) {
        problems.push(format!("{name}: max_error_m {max_error_m} must be finite and >= 0"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> LodSpec {
        LodSpec {
            source: "in.glb".to_owned(),
            output: "out.glb".to_owned(),
            levels: vec![LevelSpec {
                name: "LOD1".to_owned(),
                ratio: 0.5,
                max_error_m: 0.001,
                permissive: false,
                lock_borders: None,
                attribute_scale: 1.0,
                prune: false,
            }],
            shadow: Some(ShadowSpec {
                name: "Shadow".to_owned(),
                ratio: 0.04,
                max_error_m: 0.01,
                keep_normals: false,
                sloppy: false,
            }),
            merge: true,
            keep_animations: false,
            lock_borders: true,
            normal_weight: 0.5,
            uv_weight: 0.5,
        }
    }

    #[test]
    fn accepts_a_sane_spec_and_round_trips_ron() {
        let spec = spec();
        spec.validate().unwrap();
        let text = ron::ser::to_string_pretty(&spec, ron::ser::PrettyConfig::default()).unwrap();
        assert_eq!(LodSpec::from_ron(&text).unwrap(), spec);
    }

    #[test]
    fn rejects_bad_ratios_errors_and_duplicate_names() {
        let mut bad = spec();
        bad.levels[0].ratio = 0.0;
        assert!(bad.validate().is_err());
        let mut bad = spec();
        bad.levels[0].max_error_m = f32::NAN;
        assert!(bad.validate().is_err());
        let mut bad = spec();
        bad.levels[0].name = "Shadow".to_owned();
        assert!(bad.validate().is_err());
        let mut bad = spec();
        bad.levels.clear();
        assert!(bad.validate().is_err());
    }
}
