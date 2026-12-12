# HANDOFF R -> M: v7 pelvis (game code)

Branch `phase2/rig`. R changed no Rust. Everything below is what `src/sdk/animation/**` should pick up.

## New bones (all in the one skin of `export/Sentinel_Rig.glb`)

| Bone | Parent | Head | Carries |
|---|---|---|---|
| `Hip_Plate_Side.L/.R` | `Pelvis` | the hip pivot (= `Hip_Flex.<s>` head), rest axes = `Hip_Flex.<s>` | `<Side>_Hip_Plate_Side` (thigh-top band, front strips) + its `_Fill` |
| `Hip_Plate_Back.L/.R` | `Pelvis` | v7.1: a HINGE on the butt plate's top edge (L (0.059, 0.1148, 0.133), R (-0.0582, 0.1152, 0.1331) m Blender), rest axes = `Hip_Flex.<s>` | `<Side>_Hip_Plate_Back` (butt plates) + its `_Fill` / `_Skin` |

Motor parts ride EXISTING bones: `<Side>_Hip_Motor_Stator` on `Pelvis`, `<Side>_Hip_Motor_Rotor` on `Hip_Flex.<s>`
(the flex rotation is exactly about the drum axis, so the rotor spins in place). Nothing to compute for them.

New meshes are rigid, bone-parented nodes (like the arm parts): `Pelvis_Belt`, `Pelvis_Centre`, `*_Fill`,
`*_Hip_Liner`, `*_Window_Fill`, motor parts. `01_Hip`, `02_Thigh`, `Thigh_Strap` stay skinned but every vertex has
one weight (`Hip_Rot.<s>`). `Hip_Half` / `Hip_Flex_H` / `Hip_Abd_H` carry no weights any more (still keyed).

## Follow rule (JSON `hip_plates_v7`, both leg files)

For each plate bone, with `f, a, r` = the current pose angles (radians, = anatomical x `anat_sign`) of
`Hip_Flex`, `Hip_Abd`, `Hip_Rot` of the same side (the read-back angles `follow.rs` already computes for the
helpers):

    delta_world = R(axis_flex, k.flex * f) * R(axis_abd, k.abd * a) * R(axis_rot, k.rot * r)
    local       = rest_local * R(axis_flex_local, k.flex * f) * R(axis_abd_local, k.abd * a) * R(axis_rot_local, k.rot * r)

`axis_*` = `hip_plates_v7.axes_world_gltf` (rest, rig space); `axis_*_local` = those axes in the plate bone's rest
frame (same `local_axis` code as the helpers: conjugation distributes over the product). No translation (head on
the pivot). `clamp_deg` is 0 (no clamp) for every plate. FINAL k (v7.1): `Hip_Plate_Side` flex 0.7 / abd 0.15 / rot 0.1, `Hip_Plate_Back` 0.15 / 0.05 / 0.05 (`hip_plates_v7.bones.*.k`). The rotation is about each bone's own head: the hip pivot for the side plates, the hinge for the back plates (no translation either way).

The clips carry the rule baked at every frame (LINEAR quaternion keys), so playing one clip is already right;
compute it live in `RigStage::Followers` (next to the helpers / knee link, after foot IK) so blends and the foot IK
keep the plates exact.

## JSON keys (additive; schema string unchanged `sentinel.leg_joints.v3`)

- `hip_plates_v7`: `rule`, `pivot_blender_m`, `pivot_gltf_m`, `axes_world_blender`, `axes_world_gltf`, `anat_sign`,
  `bones.{Hip_Plate_Side.<s>, Hip_Plate_Back.<s>}` (`parent`, `head_*`, `rest_rotation_blender_wxyz`, `follow_of`,
  `k.{flex,abd,rot}`, `clamp_deg`, `parts`), `k_search`.
- `hip_motor_v7`: `stator` / `rotor` objects and bones, `axis_world_*`, radii, Meshy source.
- `v7_notes`: what changed / what is superseded (`deform_bands_v6` hip chain, `weights_v6` of the hip parts).
- `data.rs` ignores unknown fields, so the current parser and `real_leg_files_parse_and_validate` are unaffected
  (`helpers_v6` still 6 entries with k 0.5 / 0).

## Suggested Rust (M owns it)

- `rig/data.rs`: optional `hip_plates_v7: Option<HipPlatesJson>` -> `Vec<PlateFollower { bone, k: [f32; 3],
  axes_world: [Vec3; 3] }>` (axes from `axes_world_gltf`, keys Hip_Flex / Hip_Abd / Hip_Rot -> joint indices).
  Validate: k in 0..=1, axes unit, follow_of joints present.
- `rig/binding.rs`: bind the plate bones like helpers (rest_local, three local axes).
- `rig/follow.rs::follower_rotations`: after the helpers, for each plate push
  `(bone, rest_local * q(ax0, k0*f) * q(ax1, k1*a) * q(ax2, k2*r))`.
- Tests: pure maths vs the baked clip keys (like the helper test), and the golden fixture can add the plate bones.

## Rust tests

NOT run by R: the shared C: disk fell to 0.04-5 GB free several times during the run (floor 15 GB, board BLOCKED
lines 01:2x UTC) and a fresh target dir for this worktree needs ~10 GB, so R never took the build lock. Please run
`cargo test rig` and `cargo test animation` on `phase2/rig` (or after merging it). What R checked instead:
- leg JSONs: purely additive (every old field byte-for-byte identical after reload; `helpers_v6` still 6 entries,
  k 0.5 / 0), re-validated against the scene (0 mismatches) -> `real_leg_files_parse_and_validate` is unaffected;
- `tests/rig_golden/leg_cycles.ron` re-extracted from the new glb: byte-identical -> `rig/golden.rs` unaffected;
- glb: one skin (104 joints = 100 + 4 plate bones), JOINTS_0 / WEIGHTS_0 only, <= 4 influences, every clip has
  plate channels. Expected test impact: anything that counts the skin joints (100 -> 104) or meshes (167 -> 191).

## Known visual limits for the game side
- Crossing at sliding seams (README "v7 pelvis"): mostly dark-on-dark inside the hip gaps; no stretch, no grey.
- The plate keys are baked per frame; between frames linear key interpolation drifts from the rule by up to 1.5 deg (Leg_Cycle_Run, side plate at k 0.7). Computing the rule live in `RigStage::Followers` removes it; until then it is a sub-pixel wobble at game distance.
- P's `assets/Rig/export/lod/Sentinel_Lod.glb` is stale vs this glb (new meshes / bones): rerun
  `cargo run -p mesh_lod --release -- sentinel` after the merge.
- Part viewer (`tools/part-viewer/leg_rig.html`) applies the plate rule (`plateQuat`); its module script passes
  `node --check`. R could not run `__selfTest()` (the built-in browser did not load three.js from the CDN):
  serve with the `part-viewer` launch config, open `leg_rig.html`, run `__selfTest()` -> expect `plateMaxDeg` < 1.

## v7.1 additions (round 2)
- New rigid fill objects (all material `Pelvis_Fill`): `*_Skin` (inner skins of the moving plates, on their bones),
  `Pelvis_Belt_Inner_Skin` / `Pelvis_Centre_Inner_Skin` (Pelvis), `<Side>_01_Hip_Cap` and `<Side>_Hip_Motor_Bezel`
  (Hip_Rot.<s>). Liners are gone. Skin joints still 104; mesh count changes (see metrics/glb_check.json).
- Leg-only and arm-only glbs re-exported from the v7.1 blend (`scripts/export_parts.py`).

## v7.2 additions (round 3, 2026-12-10)
- **New bones `Hip_Motor.L/.R`** (parent `Hip_Rot.<s>`, deform, head on the drum axis at the rotor face, local +Y =
  the rest flex axis). Rule (JSON `hip_motor_v7.spin_bone`): local pose rotation = R(local +Y, k_spin * flex_pose),
  k_spin = -1, flex_pose = anatomical flex * anat_sign of `Hip_Flex.<s>` (radians). Baked in all 103 clips (LINEAR
  keys every frame; worst half-frame slerp error 2.1 deg on the hub spin of Leg_Cycle_Run: visual only). Skin
  joints 104 -> 106. Without a live rule the hub simply turns with the cuff (no hole, no crossing).
- **Motor parents changed**: `<Side>_Hip_Motor_Stator` Pelvis -> `Hip_Rot.<s>`; `<Side>_Hip_Motor_Rotor`
  `Hip_Flex.<s>` -> `Hip_Motor.<s>`. The drum now always sits in its window (the window is on the cuff).
- **Side plate k** = flex 0.85 / abd 0.5 / rot 0.1 (was 0.7 / 0.15 / 0.1); back plates unchanged. The live plate
  rule in the game (if M implements it) must read k from the JSON, not hard-code 0.7.
- **Materials**: `Pelvis_Fill` is gone; every fill uses an armour material (`Material.050`, `Body_Armour_Torso`,
  `Material.001`) with its own UVs. glb: 6 materials, 12 textures after dedupe.
- Geometry: `<Side>_Hip_Socket` objects deleted (hidden inside the balls); `<Side>_Hip_Ball` 1,900 tris; stators
  4,700 tris each. New pelvis geometry 79,957 triangles (brief budget 80k). Mesh count 199 -> 197.
- Rust tests: run once by R through the build queue (results on the board / LOG "v7.2 tests").
- LOD: `Sentinel_Lod.glb` stale again (rerun `cargo run -p mesh_lod --release -- sentinel` after the merge).

## Round 4 / v7.3 (2026-12-11) - what the game side needs

Bones in the one skin (106 joints): the v7.2 set, unchanged in v7.3.
| Bone | Parent | Head (Blender m) | Rule (compute live in `RigStage::Followers`, next to the helpers and the knee link) |
|---|---|---|---|
| `Hip_Plate_Side.L/.R` | `Pelvis` | the hip pivot (+-0.1095.., -0.0078.., -0.0176..) | local = rest_local * R(flex_l, 0.85 f) * R(abd_l, 0.5 a) * R(rot_l, 0.1 r) |
| `Hip_Plate_Back.L/.R` | `Pelvis` | hinge L (0.059, 0.1148, 0.133), R (-0.0582, 0.1152, 0.1331) | same form, k 0.15 / 0.05 / 0.05 |
| `Hip_Motor.L/.R` | `Hip_Rot.<s>` | on the drum axis at the rotor face | local = rest_local * R(local +Y, -1 * f) |
`f, a, r` = pose angles (radians, anatomical x `anat_sign`) of `Hip_Flex` / `Hip_Abd` / `Hip_Rot` of the same side (the
read-back angles `follow.rs` already computes for the helpers); `*_l` = `hip_plates_v7.axes_world_gltf` in the plate
bone's rest frame. Read k from the JSON (`hip_plates_v7.bones.*.k`, `hip_motor_v7.spin_bone.k_spin`), never hard-code.
Why live: the clips carry the rule baked (the glb samples integer frames; Bevy slerps each joint), which plays within
0.137 deg of the rule between keys (Loco_Sprint, side plate; 0 for the Leg_Cycle_* clips) - but a BLEND of two clips
or the foot IK changes the hip angles, and the baked plate / motor keys do not follow that: up to the full k x the
blend difference. Suggested code: `data.rs` optional `hip_plates_v7` + `hip_motor_v7.spin_bone`; `binding.rs` binds the
plate / motor bones like the helpers (rest_local + local axes); `follow.rs::follower_rotations` pushes
`(bone, rest_local * q(ax0, k0 f) * q(ax1, k1 a) * q(ax2, k2 r))` per plate and `(motor, rest_local * q(+Y, k_spin f))`.
Test: pure maths vs the baked keys of `Loco_Run` / `Leg_Cycle_Run` (like the helper test), tolerance 0.2 deg.

v7.3 changes visible to the game: the right pouch-mount face (above the right thigh pouch) is textured (was one dark
texel: a black panel in every pose); stators and cuff caps lost loose vertices / zero-area faces; blend keys every
quarter frame (glb unchanged in size). Mesh / node / joint / material counts unchanged.
