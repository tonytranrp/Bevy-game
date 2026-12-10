//! Typed, validated leg rig data from `assets/Rig/leg_{left,right}_joints.json` (schema
//! `sentinel.leg_joints.v3`). Only the fields the runtime rig needs are read (unknown fields are ignored):
//! the main joints' world axes and signs (`bones`), the helper rules (`helpers_v6`) and the knee link table
//! (`followers.link`). Which bones count as main joints mirrors `tools/part-viewer/leg_rig.html`: every bone
//! with a `rig_axis` and an `axis_world_gltf`, except the two knee link bones.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::Deserialize;

use super::maths::{LinkTable, LinkTableError, blender_to_gltf};

/// The schema this build reads.
pub const LEG_SCHEMA: &str = "sentinel.leg_joints.v3";
/// Name prefix of the knee link bones (the upper one is the follower; the lower one stays at rest).
pub const KNEE_LINK_PREFIX: &str = "Knee_Link";
/// Main joint key of the knee (the link table's input).
pub const KNEE_KEY: &str = "Knee";
/// How far from unit length an axis may be.
pub const AXIS_UNIT_TOLERANCE: f32 = 1e-3;
/// The main joints every leg must have (keys, without the side suffix).
pub const REQUIRED_JOINTS: [&str; 12] = [
    "Hip_Flex",
    "Hip_Abd",
    "Hip_Rot",
    "Knee",
    "Ankle_Flex",
    "Ankle_Inv",
    "Toe_Inner_01",
    "Toe_Inner_02",
    "Toe_Middle_01",
    "Toe_Middle_02",
    "Toe_Outer_01",
    "Toe_Outer_02",
];

/// Which leg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LegSide {
    Left,
    Right,
}

impl LegSide {
    /// The bone name suffix (`.L` / `.R`).
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Left => ".L",
            Self::Right => ".R",
        }
    }
}

/// One main joint: a single-axis bone driven by the clips.
#[derive(Debug, Clone, PartialEq)]
pub struct MainJoint {
    /// Bone (node) name, e.g. `Knee.L`.
    pub bone: String,
    /// Name without the side suffix, e.g. `Knee`.
    pub key: String,
    /// Unlocked axis in rig (glTF) space at rest, unit length.
    pub axis_world: Vec3,
    /// +1 or -1: pose angle = anatomical angle * sign.
    pub anat_sign: f32,
    /// The joint's range in pose radians (min, max): `range_human_deg` x `anat_sign`; the full turn when the
    /// JSON has no range. The foot IK keeps its joints inside it.
    pub limits_rad: (f32, f32),
}

/// The range of a joint without one in the JSON (pose radians).
pub const FULL_RANGE: (f32, f32) = (-std::f32::consts::PI, std::f32::consts::PI);

/// Pure: a JSON anatomical range (degrees) to pose radians, ordered: `pose = anatomical * sign`.
pub fn pose_limits(range_human_deg: Option<[f32; 2]>, anat_sign: f32) -> Option<(f32, f32)> {
    let [a, b] = range_human_deg?;
    let (a, b) = ((a * anat_sign).to_radians(), (b * anat_sign).to_radians());
    (a.is_finite() && b.is_finite()).then(|| (a.min(b), a.max(b)))
}

/// One helper bone: `pose = k * pose(source)` about its own axis.
#[derive(Debug, Clone, PartialEq)]
pub struct HelperBone {
    /// Bone name, e.g. `Hip_Half.L`.
    pub bone: String,
    /// Index of the source joint in [`LegRig::joints`].
    pub source: usize,
    /// The rule's factor, 0..=1.
    pub k: f32,
    /// The helper's axis in rig (glTF) space at rest, unit length (from `axis_world_blender`).
    pub axis_world: Vec3,
}

/// The knee link follower.
#[derive(Debug, Clone, PartialEq)]
pub struct KneeLink {
    /// The moving link bone, e.g. `Knee_Link_Upper.L`.
    pub bone: String,
    /// Index of the knee in [`LegRig::joints`].
    pub knee: usize,
    /// The link's axis in rig (glTF) space at rest, unit length.
    pub axis_world: Vec3,
    /// Swing (deg) per knee pose angle (deg).
    pub table: LinkTable,
}

/// One leg's validated rig rules.
#[derive(Asset, TypePath, Debug, Clone, PartialEq)]
pub struct LegRig {
    pub side: LegSide,
    pub joints: Vec<MainJoint>,
    pub helpers: Vec<HelperBone>,
    pub link: KneeLink,
}

impl LegRig {
    /// Every bone these rules drive or read (main joints, helpers, the link).
    pub fn bone_names(&self) -> impl Iterator<Item = &str> {
        self.joints
            .iter()
            .map(|joint| joint.bone.as_str())
            .chain(self.helpers.iter().map(|helper| helper.bone.as_str()))
            .chain(std::iter::once(self.link.bone.as_str()))
    }
}

/// A rule violation in a leg JSON.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RigDataError {
    #[error("schema {found:?}, expected {LEG_SCHEMA:?}")]
    Schema { found: String },
    #[error("side {0:?} is not \"L\" or \"R\"")]
    Side(String),
    #[error("bone {bone}: axis {axis:?} is not unit length")]
    AxisNotUnit { bone: String, axis: [f32; 3] },
    #[error("bone {bone}: anat_sign {sign} is not +1 or -1")]
    Sign { bone: String, sign: f32 },
    #[error("missing main joint {0}")]
    MissingJoint(String),
    #[error("bone {bone} does not belong to side {side}")]
    WrongSide { bone: String, side: &'static str },
    #[error("helper {helper}: source bone {source_bone} is not a main joint")]
    UnknownSource { helper: String, source_bone: String },
    #[error("helper {helper}: k = {k} is outside 0..=1")]
    HelperK { helper: String, k: f32 },
    #[error("knee link: {0}")]
    Link(String),
    #[error("knee link table: {0}")]
    LinkTable(#[from] LinkTableError),
    #[error("knee link table key {0:?} is not a number")]
    LinkKey(String),
    #[error("bone {bone}: range_human_deg {range:?} is not a finite (min, max) pair")]
    Range { bone: String, range: [f32; 2] },
}

// --------------------------------------------------------------------------- JSON shape (serde)

#[derive(Debug, Deserialize)]
struct LegJointsJson {
    schema: String,
    side: String,
    bones: Vec<BoneJson>,
    helpers_v6: BTreeMap<String, HelperJson>,
    followers: FollowersJson,
}

#[derive(Debug, Deserialize)]
struct BoneJson {
    name: String,
    rig_axis: Option<String>,
    axis_world_gltf: Option<[f32; 3]>,
    anat_sign: Option<f32>,
    #[serde(default)]
    range_human_deg: Option<[f32; 2]>,
}

#[derive(Debug, Deserialize)]
struct HelperJson {
    axis_world_blender: [f32; 3],
    rule: RuleJson,
}

#[derive(Debug, Deserialize)]
struct RuleJson {
    source: String,
    k: f32,
}

#[derive(Debug, Deserialize)]
struct FollowersJson {
    link: LinkJson,
}

#[derive(Debug, Deserialize)]
struct LinkJson {
    bones: Vec<String>,
    evaluated_swing_deg_per_knee_deg: BTreeMap<String, f32>,
}

/// Why a leg JSON could not be turned into a [`LegRig`].
#[derive(Debug, thiserror::Error)]
pub enum LegRigParseError {
    #[error("not valid leg JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{}", join_errors(.0))]
    Invalid(Vec<RigDataError>),
}

fn join_errors(errors: &[RigDataError]) -> String {
    errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
}

/// Parses and validates a leg JSON.
pub fn parse_leg_rig(text: &str) -> Result<LegRig, LegRigParseError> {
    let json: LegJointsJson = serde_json::from_str(text)?;
    validate(json).map_err(LegRigParseError::Invalid)
}

fn unit_axis(bone: &str, axis: [f32; 3], errors: &mut Vec<RigDataError>) -> Vec3 {
    let v = Vec3::from_array(axis);
    if !v.is_finite() || (v.length() - 1.0).abs() > AXIS_UNIT_TOLERANCE {
        errors.push(RigDataError::AxisNotUnit { bone: bone.to_owned(), axis });
        return Vec3::X;
    }
    v.normalize()
}

fn validate(json: LegJointsJson) -> Result<LegRig, Vec<RigDataError>> {
    let mut errors = Vec::new();
    if json.schema != LEG_SCHEMA {
        errors.push(RigDataError::Schema { found: json.schema.clone() });
    }
    let side = match json.side.as_str() {
        "L" => LegSide::Left,
        "R" => LegSide::Right,
        other => return Err(vec![RigDataError::Side(other.to_owned())]),
    };
    let suffix = side.suffix();
    let key_of = |bone: &str| bone.strip_suffix(suffix).map(str::to_owned);

    let mut joints = Vec::new();
    let mut link_axis = None;
    for bone in &json.bones {
        let Some(axis) = bone.axis_world_gltf else { continue };
        let Some(key) = key_of(&bone.name) else {
            errors.push(RigDataError::WrongSide { bone: bone.name.clone(), side: suffix });
            continue;
        };
        if key == format!("{KNEE_LINK_PREFIX}_Upper") {
            link_axis = Some(unit_axis(&bone.name, axis, &mut errors));
            continue;
        }
        if bone.rig_axis.is_none() || key.starts_with(KNEE_LINK_PREFIX) {
            continue;
        }
        let sign = bone.anat_sign.unwrap_or(0.0);
        if (sign.abs() - 1.0).abs() > f32::EPSILON {
            errors.push(RigDataError::Sign { bone: bone.name.clone(), sign });
        }
        let axis_world = unit_axis(&bone.name, axis, &mut errors);
        let limits_rad = match (bone.range_human_deg, pose_limits(bone.range_human_deg, sign.signum())) {
            (None, _) => FULL_RANGE,
            (Some(range), None) => {
                errors.push(RigDataError::Range { bone: bone.name.clone(), range });
                FULL_RANGE
            }
            (Some([a, b]), Some(limits)) if a > b => {
                errors.push(RigDataError::Range { bone: bone.name.clone(), range: [a, b] });
                limits
            }
            (Some(_), Some(limits)) => limits,
        };
        joints.push(MainJoint { bone: bone.name.clone(), key, axis_world, anat_sign: sign.signum(), limits_rad });
    }
    for required in REQUIRED_JOINTS {
        if !joints.iter().any(|joint| joint.key == required) {
            errors.push(RigDataError::MissingJoint(format!("{required}{suffix}")));
        }
    }

    let mut helpers = Vec::new();
    for (name, helper) in &json.helpers_v6 {
        if key_of(name).is_none() {
            errors.push(RigDataError::WrongSide { bone: name.clone(), side: suffix });
            continue;
        }
        let Some(source) = joints.iter().position(|joint| joint.bone == helper.rule.source) else {
            errors.push(RigDataError::UnknownSource { helper: name.clone(), source_bone: helper.rule.source.clone() });
            continue;
        };
        if !(0.0..=1.0).contains(&helper.rule.k) {
            errors.push(RigDataError::HelperK { helper: name.clone(), k: helper.rule.k });
        }
        let blender = Vec3::from_array(helper.axis_world_blender);
        let axis_world = unit_axis(name, blender_to_gltf(blender).to_array(), &mut errors);
        helpers.push(HelperBone { bone: name.clone(), source, k: helper.rule.k, axis_world });
    }

    let link_bone = json.followers.link.bones.first().cloned().unwrap_or_default();
    if key_of(&link_bone).as_deref() != Some(&format!("{KNEE_LINK_PREFIX}_Upper")) {
        errors.push(RigDataError::Link(format!("first link bone {link_bone:?} is not Knee_Link_Upper{suffix}")));
    }
    let knee = joints.iter().position(|joint| joint.key == KNEE_KEY);
    let mut pairs = Vec::new();
    for (key, swing) in &json.followers.link.evaluated_swing_deg_per_knee_deg {
        match key.trim().parse::<f32>() {
            Ok(knee_deg) => pairs.push((knee_deg, *swing)),
            Err(_) => errors.push(RigDataError::LinkKey(key.clone())),
        }
    }
    let table = LinkTable::new(pairs).map_err(RigDataError::from);
    let axis = link_axis.ok_or_else(|| RigDataError::Link(format!("no axis_world_gltf for {link_bone}")));
    match (table, axis, knee) {
        (Ok(table), Ok(axis_world), Some(knee)) if errors.is_empty() => {
            Ok(LegRig { side, joints, helpers, link: KneeLink { bone: link_bone, knee, axis_world, table } })
        }
        (table, axis, _) => {
            errors.extend(table.err());
            errors.extend(axis.err());
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real(file: &str) -> String {
        std::fs::read_to_string(format!("{}/assets/Rig/{file}", env!("CARGO_MANIFEST_DIR")))
            .expect("leg json in git (not LFS)")
    }

    #[test]
    fn real_leg_files_parse_and_validate() {
        for (file, side) in [("leg_left_joints.json", LegSide::Left), ("leg_right_joints.json", LegSide::Right)] {
            let rig = parse_leg_rig(&real(file)).unwrap_or_else(|error| panic!("{file}: {error}"));
            assert_eq!(rig.side, side);
            assert_eq!(rig.joints.len(), 12, "{file}: hip x3, knee, ankle x2, toes x6");
            assert_eq!(rig.helpers.len(), 6, "{file}");
            let knee = rig.joints.iter().find(|joint| joint.key == KNEE_KEY).expect("knee");
            assert_eq!(knee.bone, format!("Knee{}", side.suffix()));
            assert_eq!(rig.link.bone, format!("Knee_Link_Upper{}", side.suffix()));
            assert_eq!(rig.joints.get(rig.link.knee), Some(knee));
            // Rules from the README: half for the hip and ankle helpers, zero for the knee pad.
            for helper in &rig.helpers {
                let source = &rig.joints[helper.source].key;
                let expected = if helper.bone.starts_with("Knee_Pad") { 0.0 } else { 0.5 };
                crate::utils::testing::assert_exact_eq!(helper.k, expected, "{} (source {source})", helper.bone);
            }
            let hip_half = rig.helpers.iter().find(|h| h.bone.starts_with("Hip_Half")).expect("hip half");
            assert_eq!(rig.joints[hip_half.source].key, "Hip_Rot");
            // Link table: -5..130 deg knee, 0 at rest, 89 deg at the top.
            assert_eq!(rig.link.table.keys().first(), Some(&-5.0));
            assert_eq!(rig.link.table.keys().last(), Some(&130.0));
            // Every table entry is reproduced exactly at its key (each side has its own table).
            let json: serde_json::Value = serde_json::from_str(&real(file)).expect("json");
            let table = json["followers"]["link"]["evaluated_swing_deg_per_knee_deg"].as_object().expect("table");
            for (key, value) in table {
                let (knee, swing) = (key.parse::<f32>().expect("key"), value.as_f64().expect("value"));
                assert!((f64::from(rig.link.table.swing_deg(knee)) - swing).abs() < 1e-5, "{file} knee {knee}");
            }
            crate::utils::testing::assert_exact_eq!(rig.link.table.swing_deg(0.0), 0.0);
            assert_eq!(rig.bone_names().count(), 12 + 6 + 1);
            // Ranges: the knee flexes -5..140 deg (sign +1); the hip flexion's sign is -1 (pose = -anatomical).
            let limits = |key: &str| rig.joints.iter().find(|j| j.key == key).map(|j| j.limits_rad).expect(key);
            let deg = |(a, b): (f32, f32)| (a.to_degrees().round(), b.to_degrees().round());
            assert_eq!(deg(limits("Knee")), (-5.0, 140.0));
            assert_eq!(deg(limits("Hip_Flex")), (-120.0, 20.0));
            assert_eq!(deg(limits("Ankle_Flex")), (-20.0, 50.0));
        }
    }

    const MINIMAL: &str = r#"{
      "schema": "sentinel.leg_joints.v3", "side": "L",
      "bones": [
        {"name": "Pelvis", "rig_axis": null, "axis_world_gltf": null, "anat_sign": null},
        {"name": "Hip_Flex.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": -1},
        {"name": "Hip_Abd.L", "rig_axis": "X", "axis_world_gltf": [0, 0, -1], "anat_sign": -1},
        {"name": "Hip_Rot.L", "rig_axis": "Y", "axis_world_gltf": [0, -1, 0], "anat_sign": 1},
        {"name": "Knee.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1},
        {"name": "Knee_Link_Upper.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1},
        {"name": "Knee_Link_Lower.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1},
        {"name": "Ankle_Flex.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": -1},
        {"name": "Ankle_Inv.L", "rig_axis": "Y", "axis_world_gltf": [0, 0, 1], "anat_sign": 1},
        {"name": "Toe_Inner_01.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1},
        {"name": "Toe_Inner_02.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1},
        {"name": "Toe_Middle_01.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1},
        {"name": "Toe_Middle_02.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1},
        {"name": "Toe_Outer_01.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1},
        {"name": "Toe_Outer_02.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1}
      ],
      "helpers_v6": {
        "Hip_Half.L": {"axis_world_blender": [0, 0, -1], "rule": {"source": "Hip_Rot.L", "k": 0.5}},
        "Knee_Pad.L": {"axis_world_blender": [1, 0, 0], "rule": {"source": "Knee.L", "k": 0.0}}
      },
      "followers": {"link": {"bones": ["Knee_Link_Upper.L", "Knee_Link_Lower.L"],
        "evaluated_swing_deg_per_knee_deg": {"0": 0.0, "10": 16.5, "-5": 0.0}}}
    }"#;

    fn with(from: &str, to: &str) -> String {
        assert!(MINIMAL.contains(from), "fixture edit {from:?}");
        MINIMAL.replacen(from, to, 1)
    }

    fn errors_of(text: &str) -> Vec<RigDataError> {
        match parse_leg_rig(text) {
            Err(LegRigParseError::Invalid(errors)) => errors,
            other => panic!("expected validation errors, got {other:?}"),
        }
    }

    #[test]
    fn minimal_fixture_is_valid() {
        let rig = parse_leg_rig(MINIMAL).expect("valid");
        assert_eq!(rig.helpers.len(), 2);
        // Blender (0, 0, -1) is glTF (0, -1, 0).
        assert_eq!(rig.helpers.iter().find(|h| h.bone == "Hip_Half.L").map(|h| h.axis_world), Some(Vec3::NEG_Y));
        assert!((rig.link.table.swing_deg(5.0) - 8.25).abs() < 1e-5);
    }

    #[test]
    fn fixtures_with_errors_are_rejected() {
        assert!(matches!(parse_leg_rig("{"), Err(LegRigParseError::Json(_))));
        assert_eq!(errors_of(&with("sentinel.leg_joints.v3", "v2")), vec![RigDataError::Schema { found: "v2".into() }]);
        assert_eq!(errors_of(&with(r#""side": "L""#, r#""side": "X""#)), vec![RigDataError::Side("X".into())]);
        assert!(matches!(
            errors_of(&with(
                r#""Knee.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0]"#,
                r#""Knee.L", "rig_axis": "X", "axis_world_gltf": [1, 0.5, 0]"#
            ))
            .as_slice(),
            [RigDataError::AxisNotUnit { .. }]
        ));
        assert!(matches!(
            errors_of(&with(r#""anat_sign": -1}"#, r#""anat_sign": 0}"#)).as_slice(),
            [RigDataError::Sign { .. }]
        ));
        assert!(
            errors_of(&with(r#""name": "Ankle_Inv.L""#, r#""name": "Ankle_Other.L""#))
                .contains(&RigDataError::MissingJoint("Ankle_Inv.L".into()))
        );
        assert!(matches!(errors_of(&with(r#""k": 0.5"#, r#""k": 1.5"#)).as_slice(), [RigDataError::HelperK { .. }]));
        assert!(matches!(
            errors_of(&with(r#""source": "Hip_Rot.L""#, r#""source": "Hip_Twist.L""#)).as_slice(),
            [RigDataError::UnknownSource { .. }]
        ));
        assert!(matches!(errors_of(&with(r#""-5": 0.0"#, r#""-5.0x": 0.0"#)).as_slice(), [RigDataError::LinkKey(_)]));
        assert!(matches!(
            errors_of(&with(r#""10": 16.5, "-5": 0.0"#, r#""0.0": 1.0"#)).as_slice(),
            [RigDataError::LinkTable(LinkTableError::DuplicateKey(_))]
        ));
        assert!(matches!(
            errors_of(&with(r#""name": "Hip_Flex.L""#, r#""name": "Hip_Flex.R""#)).as_slice(),
            [RigDataError::WrongSide { .. }, RigDataError::MissingJoint(_)]
        ));
        assert!(matches!(
            errors_of(&with(r#"["Knee_Link_Upper.L", "Knee_Link_Lower.L"]"#, r#"["Knee_Link_Lower.L"]"#)).as_slice(),
            [RigDataError::Link(_)]
        ));
        assert!(matches!(
            errors_of(&with(r#""Knee.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1"#,
                r#""Knee.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": 1, "range_human_deg": [140, -5]"#))
            .as_slice(),
            [RigDataError::Range { .. }]
        ));
    }

    #[test]
    fn ranges_become_pose_limits() {
        let rig = parse_leg_rig(&with(
            r#""Hip_Flex.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": -1"#,
            r#""Hip_Flex.L", "rig_axis": "X", "axis_world_gltf": [1, 0, 0], "anat_sign": -1, "range_human_deg": [-20, 120]"#,
        ))
        .expect("valid");
        let hip = rig.joints.iter().find(|j| j.key == "Hip_Flex").expect("hip");
        assert!(
            (hip.limits_rad.0 + 120f32.to_radians()).abs() < 1e-6
                && (hip.limits_rad.1 - 20f32.to_radians()).abs() < 1e-6
        );
        let knee = rig.joints.iter().find(|j| j.key == "Knee").expect("knee");
        assert_eq!(knee.limits_rad, FULL_RANGE, "no range in the JSON: the full turn");
        assert_eq!(pose_limits(Some([f32::NAN, 1.0]), 1.0), None);
    }
}
