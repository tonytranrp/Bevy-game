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
The right arm was added to the same file later: see "v3 right" below.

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

## v3 right (2026-12-03): elbow, forearm twist, wrist, fingers, thumb — RIGHT arm

Same file: `Sentinel_Rig_Arms_v3.blend` now holds both arms. The right arm was measured and built from its own geometry,
not mirrored (for example, the mirrored left elbow axis is 0.51° off the measured right one). Game data:
`arm_right_joints.json` (schema `sentinel.arm_joints.v3`, side R). It was re-validated against the saved `.blend`:
24 bones, 34 objects and 85 pose values, 0 mismatches. Exports:
- `export/Sentinel_Arm_Right.glb`: armature nodes + 34 rigid right meshes.
- `export/Sentinel_Rig_v3.glb`: the whole rigged character, both arms + body (70 meshes).

Both exports carry all 81 actions of the file. Re-import check: 59/59 bone nodes, 0 hierarchy mismatches, max vertex error
3.2e-7 m at rest / Fist / Point. Pictures, 31 videos, `clean_ranges_v2.json` and the full log: `_inspection_v3_right/`.

### Bones
- Same chain and props as the left, with the `.R` suffix, under `Shoulder_Tuck.R`.
- Signs were verified numerically. They mirror the left:
  - Forearm_Twist `anat_sign` −1 (pronation = thumb toward the body, +X).
  - Index/Middle_Spread −1.
  - Ring/Pinky_Spread +1 (+ = away from the hand middle).
  - Every other bone +1.

### Measured pivots and axes
Numbers are in the JSON `measurement` blocks.
- **Elbow**: joint two-radius cylinder fit on both bolt walls (rms 0.71 mm, 523 points). Cross-check vs the bolt-centre
  line: 0.103° / 0.003 mm.
- **Twist**: distal forearm slice-centroid line (residual 0.90 mm). Cross-check vs the normal-based tube axis: 0.54°.
- **Finger PIP/DIP**: centre-line residual 0.018–0.083 mm. The two axis estimates agree within 0.15–3.43°.
- **MCP**: PIP axis projected ⟂ to the proximal phalanx. The knuckle-row cross-check is weak (9–25°: the fingers fan out).
- **Thumb IP**: the two estimates are 7.1° apart, so the ≤ 1° target is NOT met (the segments are short and nearly
  straight). A third estimate, the plane of the thumb's centre curve, is 5.3° from it.
- **Hinge pivots**: on the flexion side of each seam ring, 0.4 mm inside.
- **Thumb MP pivot**: moved to the level of the ring-353 centroid, because its seam runs ~45° oblique.

### Joint rebuilds
- Every elbow, MCP, PIP, DIP and thumb CMC-abduction / MP / IP hinge was rebuilt as a dome + socket surface of revolution
  about its measured axis.
- New objects: `Right_<F>_Knuckle_01_Cover`, `Right_Thumb_Knuckle_01_Cover`, `Right_Elbow_Joint_Cover`.
- The twist uses a plane cut ⟂ the twist axis.
- Spread, CMC flex and both wrist axes were NOT rebuilt (same reason as the left).
- **Front elbow link removed**: `Right_Elbow_Hinge_Front` sits in the forearm's swept crook and hits the upper arm from 1°
  of flex (164 pairs). It is kept hidden and unchanged as `_backup_hands_Right/Right_Elbow_Hinge_Front_REMOVED`. At rest,
  the crook now shows the faceted dark `Joint_Metal_v3` pin barrel (r 29.5 mm).
- **Integrity**: original vertices outside the joint regions are bit-identical. Farthest changed vertex from its own pivot:
  - fingers 18.7–27.2 mm, thumb 24.3–27.2 mm;
  - hand 32.1 mm, wrist ring 49.0 mm;
  - forearm 121.5 mm, elbow housing 104.4 mm, upper arm 134.7 mm.
- Saved-file hash compare vs the left-only file:
  - 74 meshes identical (all `Left_*`, `Body_*`, the shoulder pieces, both right bolts, all backups), world-matrix change
    0.0.
  - 35 old bones, 43 old actions and 10 drivers unchanged.
- Six orphan packed images and the orphan material `_sp_col_980` (0 users) were dropped by Blender on save.

### Clean ranges
Every 1° of each sweep was checked: 2,379 frames, 26 views × 40,000 rays.
- **vis+see** = 0 visible intersections and 0 see-through rays.
- **all** = vis+see and also 0 enclosed gap windows ≤ 6 mm.

The right agent's gap rule is stricter than the left's: it counts small enclosed openings, so the "all" ranges are not
comparable with the left's. Zooms of every gap-spot type showed that in single-joint sweeps these spots are dark creases,
dome flanks or silhouette rims, never background. Real background shows only in the fist (see the remaining defects).

| Bone | Human | Clean vis+see | Clean all | Reduced (vis+see < human) |
|---|---|---|---|---|
| Elbow | −5..150 | −5..141 (rebuilt for −5..100; hidden upper-arm pairs from 104) | −5..141 | yes: use −5..100 |
| Forearm_Twist | −80..80 | −80..80 | −80..80 | no |
| Wrist_Flex | −70..80 | 0..3 | 0..3 | yes (not rebuilt; ring/hand intersect) |
| Wrist_Dev | −20..30 | −20..4 | −1..1 | yes |
| Index/Middle/Ring/Pinky_01 | −20..90 | −20..90 | I 0..48, M 0..0, R 0..0, P −20..35 | no |
| _02 (all fingers) | 0..100 | 0..100 | I 0..3, M 0..31, R 0..33, P 0..11 | no |
| _03 (all fingers) | 0..80 | 0..80 | I 0..1, M 0..39, R 0..35, P 0..41 | no |
| Index_Spread | −20..20 | −12..12 | −12..2 | yes |
| Middle_Spread | −10..10 | −10..10 | 0..0 | no |
| Ring_Spread | −20..20 | −20..20 | −20..6 | no |
| Pinky_Spread | −20..20 | −20..20 | −20..20 | no |
| Thumb_CMC_Flex | −25..25 | −25..15 | −10..4 | yes |
| Thumb_CMC_Abd | 0..60 | 0..60 | 0..4 | no |
| Thumb_02 (MP) | 0..55 | 0..55 | 0..0 | no |
| Thumb_03 (IP) | −10..80 | −1..80 | −1..0 | yes: built 0..80; extension needs a 4.2 mm dorsal step at rest on the 45° oblique seam |

### Combined checks (vis+see fails / gap-spot fails)
| Check | Frames | vis+see fails | Gap-spot fails | Notes |
|---|---|---|---|---|
| Elbow × twist | 63 | 0 | 0 | |
| Wrist flex × dev | 35 | 10 | 4 | |
| Spread × curl | 36 | 1 | 6 | |
| Poses | 6 | 0 | 5 | |
| Fist curl | 101 | 20 | 96 | max 12 Middle\|Ring pairs |
| Thumb opposition | 44 | 0 | 35 | |

- **Fist path**: Fist = MCP 85 / PIP 55 / DIP 20, curled with Ring/Pinky_Spread 16·s. This is the best of the 4 tested
  variants (old 12·sin path: 34 failing frames). Neighbour fingers converge: their MCP axes are 18° / 22° / 8° apart.
- **Opposition limits**: the thumb cannot reach the fingertips within MP 55 / IP 80 / CMC ±25 / abduction 60 (there is no
  CMC rotation axis). Closest pad-to-pad distances: Index 17.3 mm, Middle 20.4, Ring 30.5, Pinky 44.8.

### Remaining defects (from the heavy-zoom inspection of all 96 contact sheets; not fixed)
- **Fist channel**: in the fist curl from ~40 %, background shows through a channel ~1–3 mm × 20 mm between the knuckle
  covers and the flexed proximals. It has no inter-knuckle web. The verifier under-reports it (gap windows ≤ 6 mm). The
  left fist shows the same.
- **Thumb extremes** (Fist, Point, opposition, CMC_Abd > ~30, MP > ~8, IP > ~5): flat cut faces show (dark ellipse
  ~25 × 13 mm under the metacarpal, pale disc ~22 × 9 mm at the MP, dark disc ≤ 18 mm at the IP). They are solid, not
  see-through.
- **PIP 80–100** (index, middle): open socket cavity 6–10 mm with ragged 2–4 mm rim shards. The verifier passes it.
- **Elbow flex > ~25**: spiky textured rim of the forearm next to the outer bolt, exposed. It comes from the elbow cut
  through the crumpled reconstructed forearm surface.
- **Small cosmetic items**:
  - stair-step notches at the PIP/DIP lateral pins;
  - pinky MCP outer recess 4 × 3 mm;
  - twist seam step ≤ 1.5 mm;
  - wrist dorsal dark dome, and wrist ring/hand intersections outside 0..3 / −20..4.

### Test actions
`R3_S_*`, `R3_C_*`, `R3_P_Poses`, `R3_PoseLibrary`, `R3_Pose_*` and `R3_Arm_Demo` (fake users).
