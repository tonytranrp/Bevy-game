# Rig — Sentinel shoulder pitch

Blender work file for rigging the Sentinel. Not loaded by the game yet: the game still uses the
uncut `assets/Body` and `assets/Arms` glTF parts.

| File | What |
|---|---|
| `Sentinel_Rig_ShoulderPitch.blend` | Body + both arms with the shoulders cut out and a pitch rig (Git LFS, compressed) |
| `_inspection/` | Planned-vs-drawn cut, cut close-ups, rig axes, pose sheet, clipping close-ups, demo video |
| `_inspection/shoulder_pitch_LOG.md` | Full measurement log of the cut and rig (numbers below come from it) |

## What is in the .blend

- **Cut** (2026-12-02): `Body_Torso` was split along the user's drawn line (top follows the
  armour-plate groove, then straight down through the whole armpit, through the top armour).
  - New pieces: `Left_00_ShoulderPitch` (collection `Arms_Left`), `Right_00_ShoulderPitch` (`Arms_Right`).
  - No remesh: original vertices bit-identical, 1,060 triangles split, 1,131 new vertices,
    total area change -2.4e-10 m², UVs and custom normals carried over.
  - Backup of the uncut torso: `_backup_shoulder_pitch/Body_Torso_BACKUP` (hidden).
  - Guide curves (hidden): `_shoulder_pitch_guides/_plan_L/_plan_R` (planned), `_cut_L/_cut_R` (actual).
  - Each shoulder piece also holds 2 hidden internal "slot wall" scraps (between overlapping
    plates); the right piece holds a pre-existing 38-face loose shard.
- **Rig**: armature `Sentinel_Rig` (collection `Rig`): `Root`, `Shoulder_Pitch.L`, `Shoulder_Pitch.R`.
  - Heads at (±167.26, 38.96, 533.61) mm = shoulder dome sphere centre (natural ball centre).
  - Each bone points along ±X, so **local Y is the pitch axis**; only local Y rotation is unlocked.
  - Forward pitch sign is stored on each pose bone as `pitch_forward_sign`: `.L` = -1, `.R` = +1.
  - Each shoulder piece + its 24 arm parts are bone-parented (rigid, no weights) to its pitch bone.
- **Action** `Shoulder_Pitch_Demo` (frames 1–240): forward 90°, back -45°, overhead 150°,
  alternating swing. Rendered as `_inspection/11_pitch_demo.mp4`.

## Known problems (next step)

- Rotating the piece opens the cut: up to ~34–38 mm gaps that show the hollow inside of the body.
- The piece edge sinks into the chest/back plates (intersecting triangle pairs, left side:
  -45° 112, +45° 187, +90° 257, +150° 19 + upper arm). See `_inspection/10_clip_*.png`
  (red = intersections, yellow = body cut edge, blue = shoulder cut edge).
- No yaw yet; the layered shoulder plates do not contract when the arm rises.

Coordinates: character faces -Y, Left = +X, metres (Blender). Mesh_0 is not in this file and was never modified.

## v2 (2026-12-02): yaw, ball/socket, split shoulder plates — NOT clean yet

File: `Sentinel_Rig_ShoulderBall_v2.blend` (v1 file above untouched). Game data: `shoulder_joint.json`.
Pictures, 3 videos and the full measurement log: `_inspection_v2/` (`shoulder_v2_LOG.md`).

- **Rig**: `Root -> Shoulder_Yaw.<s> -> Shoulder_Pitch.<s> -> Shoulder_Tuck.<s> -> Shoulder_Plate_01/02.<s>`, all heads on the
  v1 pivot (±167.26, 38.96, 533.61) mm. Yaw = bone-local Y = world +Z (vertical); `yaw_outward_sign` .L +1 / .R −1
  (pitch 90 + yaw 30 moves the hand 0.203 m outward on both sides). Pitch convention unchanged.
  `Shoulder_Tuck` has a driven uniform scale: 1 − 0.015·smoothstep(clamp(√(pitch²+yaw²)/4°)) so the moving shell passes
  under the torso shell; exactly 1.0 at rest. Every arm mesh hangs on the tuck bone.
- **Plates**: the two overlapping rows of the dome were separated from `<Side>_00_ShoulderPitch` along their real seams
  (whole faces, no new vertices; seam paths 87–96 % on the groove bottom, mean offset 0.03–0.32 mm) into
  `<Side>_Plate_01` (row under the cap) and `<Side>_Plate_02`. They rotate about a front-back axis through the pivot
  (`Shoulder_Plate_*` bone Y) by 2° / 4° · smoothstep(clamp((max(0,pitch)+max(0,yaw))/120°)), towards the cap.
- **Ball / socket**: `<Side>_Socket` (static, bone `Root`, sphere cup r 0.062 m over the torso hole) and `<Side>_Ball`
  (moving, sphere cap r 0.065 m over the piece), material `Joint_DarkMetal`. Below every surface of the other side, so
  they never intersect; where the cut opens you see a dark ball instead of the hollow body.
- **Rest pose** renders identical to v1 (16 views, mean diff ≤ 0.001/255). Original vertices bit-identical.
- **Measured problems (every frame, both sides)**: outside the rest pose the joint is NOT clean. Visible intersecting
  triangle pairs up to ~1,000 (pitch) / ~1,750 (yaw) / ~2,200 (combined), see-through rays up to 1.2–2.9 % of the
  1,040,000 test rays, uncovered gap up to 33 mm (pitch) and 113–130 mm (yaw > ~75°). Clean range = rest only.
  Causes: the sculpted plates have no clearance (even 0.25° creates intersections), the v1 cut is not a surface of
  revolution for yaw, and the moving shell shows its inner (back) side at the cut rims (a stricter outside-visibility
  classification lowers the see-through counts only 15-30 %, e.g. L pitch 90: 12,080 -> 10,058 rays).
  Test actions: `Test_Pitch`, `Test_Yaw`, `Test_Combined`, `Shoulder_Demo` (fake users).

## v3 left (2026-12-03): elbow, forearm twist, wrist, fingers, thumb — LEFT arm only

File: `Sentinel_Rig_Arms_v3.blend` (v1/v2 files above untouched). Game data: `arm_left_joints.json`
(schema `sentinel.arm_joints.v3`, validated against the scene: 0 mismatches). Export: `export/Sentinel_Arm_Left.glb`
(armature nodes + 34 rigid bone-parented left meshes + 43 actions; re-import check: 35/35 bone nodes, 0 hierarchy
mismatches, max vertex error 3.0e-7 m at rest / Fist / Point). Pictures, videos and the full log: `_inspection_v3_left/`.
The right arm is not rigged yet in v3.

- **Bones** (all under `Shoulder_Tuck.L`, one unlocked rotation axis each, sign props `rig_axis`, `anat_sign`,
  `<flex|spread|pronation|ulnar|abduction>_sign`, `range_human_min/max`): `Elbow -> Forearm_Twist -> Wrist_Flex -> Wrist_Dev
  -> <Index|Middle|Ring|Pinky>_Spread -> _01 -> _02 -> _03` and `Wrist_Dev -> Thumb_CMC_Flex -> Thumb_CMC_Abd -> Thumb_02 -> Thumb_03`.
  Pose angle = anatomical angle × `anat_sign` about the bone's `rig_axis` (X; Y for the twist).
- **Measured pivots/axes** (least-squares fits + an independent cross-check, numbers in the JSON `measurement` blocks):
  elbow = joint two-radius cylinder fit on both bolt walls (rms 0.64 mm, 384 pts; vs bolt-centre line 0.107° / 0.004 mm);
  twist = distal forearm slice-centroid line (residual 0.79 mm; vs normal-based tube axis 1.05°); finger PIP/DIP =
  cross product of segment centre lines (residual 0.04–0.10 mm) vs normal-based tube axes: 0.48–3.66° apart;
  MCP = PIP axis projected ⟂ to the proximal phalanx (cross-check vs knuckle row 1.8–20.8°: weak, the fingers fan out).
- **Joint rebuilds**: every hinge (elbow, MCP, PIP, DIP, thumb CMC abduction / MP / IP) is a surface of revolution about its
  measured axis (dome + socket, 0.3 mm radial / 0.6° / 0.2 mm clearances). New objects: `Left_<F>_Knuckle_01_Cover`,
  `Left_Thumb_Knuckle_01_Cover`, `Left_Elbow_Joint_Cover`; cut faces use material `Joint_Metal_v3`. Twist = plane cut
  ⟂ the twist axis. Original vertices outside the joint regions are bit-identical (farthest changed vertex from its pivot:
  fingers ≤ 26.6 mm, hand 30.8, wrist ring 49.1, elbow ≤ 121.9 mm). All non-left meshes and the left shoulder pieces are
  md5-identical. `Left_Elbow_Hinge_Front` was removed (it sits in the forearm's swept crook).
- **Clean ranges** (0 visible intersections, 0 see-through rays, 0 uncovered gaps, every 1° of each sweep, 26 views ×
  40,000 rays): Elbow −5..105 (human 150); Forearm_Twist −80..80; finger _01 −20..90, _02 0..100, _03 0..80; Thumb_CMC_Abd
  0..60, Thumb_02 0..55, Thumb_03 −10..80; Index_Spread −7..20, Middle_Spread −10..10, Ring_Spread −15..20, Pinky_Spread
  −20..20; Thumb_CMC_Flex −22..21; Wrist_Flex −52..0 (human −70..80); Wrist_Dev −20..1 (human −20..30).
  Spread, CMC flex and both wrist axes were NOT rebuilt: hidden (not visible) intersections remain inside their ranges.
- **Pose library** (`L3_PoseLibrary`, `L3_Pose_*`): Relaxed, Open, Fist, Point, Grip, ThumbsUp — all 0/0/0. The human fist
  (MCP 90 / PIP 100 / DIP 80) drives every fingertip into the palm, so Fist = MCP 85 / PIP 55 / DIP 20.
  Combined checks: thumb opposition 0/44 frames fail; fist curl 1/101 (86 %: 4 visible index/middle tip pairs).
- Test actions: `L3_S_*` (1° sweeps), `L3_C_*` (combined), `L3_P_Poses`, `L3_Arm_Demo` (fake users).
