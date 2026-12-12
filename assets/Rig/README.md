# Rig — Sentinel (shoulders, arms, legs)

One Blender work file holds the whole rigged character. The game loads `export/Sentinel_Rig.glb` (stage `sentinel_rig`)
for the player's Sentinel; the front end still uses the uncut `assets/Body`, `assets/Arms` and `assets/Legs` glTF parts. Older builds (shoulder pitch v1, shoulder ball v2 file,
arms v3 file, legs v4 / v5) were removed on 2026-12-07; the tracked ones are still in git history.

| File | What |
|---|---|
| `Sentinel_Rig.blend` | Body + shoulders (v2 rig) + both arms (v3) + legs (v6) + pelvis (v7: split plates on follower bones, hip actuators, fills) in armature `Sentinel_Rig` (Git LFS, compressed). `Body_Torso` / `Body_Head` hang on the `Root` bone, so the whole body follows the root height offsets of the leg cycles. |
| `export/Sentinel_Rig.glb` | Whole character: 167 meshes, one skin of all 100 bones, 103 actions (arm, shoulder and leg tests, poses, cycles, the `Loco_*` locomotion cycles); textures and materials de-duplicated after export (9 textures, 5 materials) |
| `export/Sentinel_Arm_Left.glb`, `export/Sentinel_Arm_Right.glb` | One arm each (rigid bone-parented parts, arm actions) |
| `export/Sentinel_Leg_Left.glb`, `export/Sentinel_Leg_Right.glb` | One leg each (skinned, max 4 influences, deform bones only) |
| `shoulder_joint.json` | Shoulder yaw / pitch / tuck / plate rules (schema of the v2 shoulder) |
| `arm_left_joints.json`, `arm_right_joints.json` | Arm joints (schema `sentinel.arm_joints.v3`) |
| `leg_left_joints.json`, `leg_right_joints.json` | Leg joints, helper-bone rules, knee-link table, clean ranges (schema `sentinel.leg_joints.v3`) |
| `_inspection_shoulders/`, `_inspection_arm_left/`, `_inspection_arm_right/`, `_inspection_legs/` | Pictures, videos and the full measurement log of each part |
| `scripts/author_cycles.py` | Authors `Loco_Walk` / `Loco_Run` / `Loco_Sprint` in the blend (headless Blender; see "Locomotion cycles") |
| `scripts/export_rig.py`, `scripts/dedupe_glb.py` | Exports `export/Sentinel_Rig.glb` with the settings of every earlier export, then de-duplicates its textures / materials (JSON chunk only) |
| `scripts/render_cycles.py` | Workbench contact frames of cycles from the GAME camera distance (side and back three-quarter) |

Interactive check: `tools/part-viewer/leg_rig.html` (served by the `part-viewer` launch config) poses the legs live
on `export/Sentinel_Rig.glb` with sliders, draggable joints, foot IK and cycle playback; `__selfTest()` in its console
compares its helper-bone / knee-link / root-height maths with the baked clips.

Coordinates: character faces -Y, Left = +X, metres (Blender). Mesh_0 is not in this file and was never modified.
Section titles below keep the build numbers they were made under (shoulders v2, arms v3, legs v6).

## v2 (2026-12-02): yaw, ball/socket, split shoulder plates — NOT clean yet

Built in the former `Sentinel_Rig_ShoulderBall_v2.blend`, now part of `Sentinel_Rig.blend`. Game data: `shoulder_joint.json`.
Pictures, 3 videos and the full measurement log: `_inspection_shoulders/` (`shoulder_v2_LOG.md`).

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

Built in the former `Sentinel_Rig.blend`, now part of `Sentinel_Rig.blend`. Game data: `arm_left_joints.json`
(schema `sentinel.arm_joints.v3`, validated against the scene: 0 mismatches). Export: `export/Sentinel_Arm_Left.glb`
(armature nodes + 34 rigid bone-parented left meshes + 43 actions; re-import check: 35/35 bone nodes, 0 hierarchy
mismatches, max vertex error 3.0e-7 m at rest / Fist / Point). Pictures, videos and the full log: `_inspection_arm_left/`.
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

The same build holds both arms. The right arm was measured and built from its own geometry,
not mirrored (for example, the mirrored left elbow axis is 0.51° off the measured right one). Game data:
`arm_right_joints.json` (schema `sentinel.arm_joints.v3`, side R). It was re-validated against the saved `.blend`:
24 bones, 34 objects and 85 pose values, 0 mismatches. Exports:
- `export/Sentinel_Arm_Right.glb`: armature nodes + 34 rigid right meshes.
- (The arms-only whole-character export of this build was replaced by `export/Sentinel_Rig.glb`.)

The arm export carried all 81 actions of the file. Re-import check: 59/59 bone nodes, 0 hierarchy mismatches, max vertex error
3.2e-7 m at rest / Fist / Point. Pictures, 31 videos, `clean_ranges_v2.json` and the full log: `_inspection_arm_right/`.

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

## v6 legs (skinned) (2026-12-04): game-standard skin weights + helper bones, judged from the game camera — NOT clean

File: `Sentinel_Rig.blend`. Game data:
`leg_left_joints.json`, `leg_right_joints.json` (schema `sentinel.leg_joints.v3`). Exports: `export/Sentinel_Leg_Left.glb`,
`export/Sentinel_Leg_Right.glb`, `export/Sentinel_Rig.glb`. Pictures, videos, metric CSVs, `clean_ranges_left/right.json`
and the full log: `_inspection_legs/`
(`sheets/` GAME + CLOSE contact sheets per cycle and sweep, `zoom/` heavy-zoom sheets, `rest/` v4 vs v6 rest look,
`checks/` the pictures behind the knee and pouch decisions, `videos/` every cycle, every sweep and `v6_demo_all_cycles.mp4`,
`metrics/` one CSV per test and side).

### What changed
- The 95 leg parts of both legs are skinned meshes (Armature modifier on `Sentinel_Rig`, object parent instead of bone
  parent). No vertex moved: geometry, UVs and topology are md5-identical to v5, and the skinned rest pose matches the
  old rest within 1.6e-7 m. Hard parts (bolts, discs, knuckles, kneecap, ankle balls / fins / bolts / front plate /
  bracket, foot bolts, toe tips, pouches) have one weight on one bone. Max 4 influences, weights sum to 1.
- The v5 geometry is kept: knee carve, machined seam caps, rocker link, toe root domes. Body, arms, hands, shoulders and
  head are unchanged (hashes); the body got no weights.
- Helper bones (all keyed in every leg action with their evaluated value, so glTF / Bevy play them without drivers;
  Blender drivers only for the live preview; rule + per-degree table in the JSON `helpers_v6`):
  - `Hip_Flex_H` / `Hip_Abd_H` / `Hip_Half` (children of `Pelvis`, at the hip pivot): each = 0.5 × the main hip bone, so the
    chain is half of the hip rotation. Only `Hip_Half` carries weights.
  - `Ankle_Flex_H` (0.5 × `Ankle_Flex`, child of `Knee`) → `Ankle_Half` (0.5 × `Ankle_Inv`).
  - `Knee_Pad` (child of `Knee`, at the measured kneecap bottom contact, ρ 46.6 / 46.0 mm): the kneecap rides on it. The
    measured best rule is 0 extra rotation (0.8 / 0.9 × knee pushed the kneecap into the drum), so the kneecap turns
    with the shin.
- Deform bands (JSON `deform_bands_v6`; outside them every vertex is 100 % on one bone):
  - **Hip:** `01_Hip`, `02_Thigh`, `Thigh_Strap`: `Pelvis → Hip_Half → Hip_Rot` by smoothstep of the distance below the
    hip cut plane, 4..160 mm. The cuff rim stays on `Pelvis` (continuous with the body).
  - **Knee:** none. It stays the v5 rigid hinge core + rocker link (see below).
  - **Ankle:** "half hub": the `05_Ankle` block, balls, bolts, fins, front plate and Achilles bracket are rigid on
    `Ankle_Half`. The shin side (`04_Shin`, `Shin_Plate`, `Calf_Pistons`) holds 0.5 up to 25 mm above the measured C4
    seam and fades to `Knee` at 130 mm. The foot side (`06_Foot`, `07_Heel`) is 0.5 at the measured C5 seam plane and
    reaches `Ankle_Inv` 30° below it (seen from the ankle axis) or beyond ρ 122–150 mm.
  - **Toes:** neighbouring claw bases / domes share their fused sides 50/50 within 10 mm; base → tip band 15 mm.
- Feet on the ground: `Root` keys in the cycles keep the lowest skinned sole point on the rest ground (0 mm sink on every
  frame). Max drop: Walk 18, Run 78, Crouch 404, Kneel 305, Sit 294, Land 246, JumpTuck 312, Idle 16 mm (= v5).
  The `Leg_Pose_*` actions have no `Root` channel: reset `Root` before playing one.
- 2026-12-07 fix: `Body_Torso` and `Body_Head` were not parented to the rig, so a `Root` drop (Crouch 404 mm) moved
  the arms and legs away from the torso. They now hang on the `Root` bone (rest pose unchanged, 1.3e-7 m); checked at
  mid-Crouch: torso and upper arm both drop 403.7 mm. `export/Sentinel_Rig.glb` re-exported.
- The knee link (`Knee_Link_Upper`) follows the knee through a non-linear table. The clips match it at every keyframe
  (0.03°), but linear interpolation between keyframes can be up to 10° off in fast moves (Run, Land): in Bevy compute it
  from the knee every frame (table `followers.link` in the leg JSON) or sample the clips densely.

### Knee: why it stays rigid
A shared deform field over the thigh and shin shells needs > 100 % strain at 130°, or crosses the rigid housings
(tried and rejected, see the log). A "half hub" (whole core on a half-angle bone) squashes the bands by 39 % already at 60°.
The knee keeps the v5 hinge core and rocker. From the GAME camera the knee shows no crossing (≤ 15 px over 24 views) up to
**74° left / 79° right**. Then the rocker link hits the calf (80–90°) and the thigh back hits the shin (95°+); 545 / 416 px at
130°. CLOSE crossing stays ≤ 0.05 % of leg pixels up to 79° / 85°. The rocker lifts off the housing from 2° (left) / 5° (right),
and the background shows through the U link from the side up to 79° / 101°. To unlock the knee you need geometry: carve the lower
thigh back and the calf top (visible armour), and replace the rocker with a link that slides into the housing.

### Verification (GAME = 24 views, 3.5 m behind / 1.6 m up, 50° FOV, 1280×720; CLOSE = 16 views at 1.4 m; every 1°)
Strict gates (see-through 0 incl. back-face specks, crossing 0, band stretch ≤ 30 %, volume ≥ 85 %, 0 visible flips) pass at
**no angle on any bone** (the GAME see-through never reaches 0: 15–50 px of rest-level specks). The noise-level ranges use these
gates: GAME crossing ≤ 15 px, raw caps ≤ 15, new holes ≤ 15 (summed over 24 views of ~141k leg px); CLOSE crossing ≤ 0.05 %; band:
stretch ≤ 0.30, volume ≥ 0.85, 0 visible flips.

| Bone (game range) | Left GAME / band | Right GAME / band |
|---|---|---|
| Hip_Flex (-25..110) | -25..28 / -13..16 | 0..0 (thigh pouch) / -13..16 |
| Hip_Abd (-15..35) | -9..17 / -15..15 | 0..0 (thigh pouch) / -15..15 |
| Hip_Rot (-30..30) | -35..14 / -23..23 | 0..0 (thigh pouch) / -23..22 |
| Knee (0..130) | crossing 0..74, holes from 2 / no band | crossing 0..79, holes from 5 / no band |
| Ankle_Flex (-45..25) | -50..25 / -17..16 | -32..25 / -17..16 |
| Ankle_Inv (-15..15) | -11..20 / -11..7 | -13..20 / -8..8 |
| Toe_*_01 (-45..20) | Inner -39..20, Middle -4..13, Outer -27..16 / -5..5 | Inner -60..30, Middle -2..20, Outer -21..8 / -5..5 |
| Toe_*_02 (0..20) | 0..30 (Middle 0..15) / 0..5 | 0..30 / 0..5 |

- **Hip stretch is geometric:** 0.0185 per degree (0.30 at ~16°, 0.56 at 30°, 1.16 at 60°, 2.1 at 110°). The back of the cuff
  sits ~100 mm from the pivot, so a 156 mm band must stretch by about θ × 100 / 156. From 54° of flexion, the front crease
  folds (4–223 visible flipped faces).
- **Right hip:** `Right_Thigh_Pouch` (rigid on `Hip_Rot.R`) spans the whole hip band, so its top cuts into `01_Hip` and opens the
  cuff's cut caps from 1° (GAME 28–884 px). Rigid on `Hip_Half` doubled it, and skinning it with the hip field twisted the box
  (both tried, see the log). Fix needs geometry: hang the pouch from the belt, or move it below the band.
- **Ankle:** GAME crossing 4–15 px over the whole range (`06_Foot|Ankle_Ball_Inner` 3–6 px); heel cut cap 7–21 px at inversion.
- **Toes:** stretch 2.4–3.2 at -45° (V fold at the toe root). When one claw moves alone, the machined caps of the neighbour
  tips show (≤ 266 px).
- **Cycles** (GAME crossing median / max px, left | right): Walk 13/26 | 142/199, Run 18/163 | 190/429, Idle 4/16 | 80/93,
  Crouch 142/234 | 280/345, Kneel 49/67 | 501/501, Sit 53/67 | 341/371, HighStep 159/222 | 0/0, Land 69/231 | 476/476,
  JumpTuck 211/649 | 400/667 (the feet touch each other in the tuck). Feet: 0 mm sink.
- Rest look v4 → v6: ≤ 0.015 % of character pixels in 32 GAME/CLOSE views, ≤ 0.32 % in 48 zoom views.
- glb: one skin per file (84 / 84 / 100 joints = inverseBindMatrices), JOINTS_0/WEIGHTS_0 only, ≤ 4 influences, weights sum to 1.
  Re-import: 0 hierarchy mismatches in `Sentinel_Rig.glb` (exported with every bone in the skin, because the rigid arm parts
  hang on non-deform arm bones). Max vertex error vs Blender: 7.9e-7 m (rest, Walk mid-stride, Crouch, Kneel).
  The leg-only files use deform bones only.
- JSON reloaded and validated against the scene: 0 mismatches on both sides.
- Meshy: not used (0 credits). The two gaps that remain (rear link window, right pouch crossing) are between moving rigid parts.
  A cover would have to compress ~70 % or sit inside the same crossing.

## v7 pelvis (2026-12-09): rigid plates on follower bones, hip actuators, belt split, Meshy fills — NOT clean

File: `Sentinel_Rig.blend`; export `export/Sentinel_Rig.glb` (104 joints, 296 nodes, 191 meshes, 103 actions, deduped
15 textures / 7 materials). Game data: `hip_plates_v7`, `hip_motor_v7`, `v7_notes` in both leg JSONs (additive,
schema unchanged). Scripts: `scripts/pelvis_*.py` (rebuild chain in `_inspection_pelvis/LOG.md`, section 5).
Pictures, metrics, Meshy ledger and the full log: `_inspection_pelvis/` (`plan/`, `before/`, `after/`, `sheets/`,
`zoom/`, `videos/`, `metrics/`, `meshy/LEDGER.md`, `HANDOFF_M.md`). The leg-only and arm-only glbs are v6 (not
re-exported).

### What changed
- **Split along the real seams.** `Body_Torso` carried the whole pelvis armour. A groove-score watershed (86 plates)
  picks whole plates, every border is then snapped to the groove bottom (91.8 % of border vertices on groove-bottom
  vertices, mean offset 0.15 mm; whole faces only, no vertex moved): `Pelvis_Belt` (belt, six buckles, the hanger
  plates under it, the pouch stumps) and `Pelvis_Centre` (crotch plate between the user's red lines, crotch bridge,
  lumbar plate, spine channel, tailbone) on `Pelvis`; per side `<Side>_Hip_Plate_Side` (thigh-top band, front
  strips) and `<Side>_Hip_Plate_Back` (butt plates, split on the centre channel); `Body_Torso` keeps the upper torso.
- **Follower bones** `Hip_Plate_Side.<s>`, `Hip_Plate_Back.<s>` (children of `Pelvis`, head on the hip pivot, rest =
  `Hip_Flex.<s>`): delta = R(flex axis, k f) R(abd axis, k a) R(rot axis, k r) about the rest hip axes, k = 0.3 on
  every axis (k search 0.0..0.7, LOG section 6). Baked at every frame of all 103 actions (worst half-frame error
  0.64 deg in Leg_Cycle_Run).
- **No skin band any more**: `01_Hip`, `02_Thigh`, `Thigh_Strap` rigid on `Hip_Rot` (stretch 0 everywhere; v6 band:
  up to 2.12 = 212 % at flex 110).
- **Hip actuators** (Meshy meshy-7.5 multi-image-to-3d from Blender blockout renders, retextured in the armour
  style): stator on `Pelvis`, rotor on `Hip_Flex` (spins exactly about the drum axis = the measured flex axis), seen
  through a round window in the cuff side with a socket cup behind it; 18,000 tris per side.
- **Belt and accessories**: belt pouches stay separate rigid objects on `Pelvis`; the pouch / stump caps (the user's
  "grey card") are deleted, the pouch meets its stump directly. `Right_Thigh_Pouch` moved 45 mm down the thigh.
- **Fills** (D5): 10 mm walls inside every moving cut edge and the cuff top rims, liners 14 mm behind the moving
  plates (6,000 tris per side), the v5 hip ball / socket; one atlas retextured by Meshy (material `Pelvis_Fill`).
  The planar leg caps and cuff caps are gone; no grey or untextured surface is left (grey px 0 in every pose).
- Meshy: 3 tasks, 55 credits (`_inspection_pelvis/meshy/LEDGER.md`).

### Numbers (GAME = 24 views 3.5511 m, 50 deg, 1280x720; crossing = new intersection px within 3 mm of the
crossing line, hip region; see LOG section 7 for every sweep, cycle and the CLOSE checks)

| Sweep (left) | before v6: crossing median / max, stretch | after v7: crossing median / max, stretch |
|---|---|---|
| Hip_Flex -25..110 | 138 / 202 px, 2.12 | 494 / 721 px, 0 |
| Hip_Abd -15..35 | 137 / 169 px, 0.67 | 457 / 1,038 px, 0 |
| Hip_Rot -30..30 | 164 / 190 px, 0.40 | 480 / 805 px, 0 |

- Rest look: 1.97 % of character px change over 40 GAME / CLOSE views, all of it the right thigh pouch's new place
  and the two motors (`after/rest_diff_close.jpg`); everything else identical.
- glb: one skin, <= 4 influences, weights sum to 1 (1e-7), vertex error vs Blender <= 1.8e-7 m at rest, Loco_Walk
  and Crouch; every animation has plate channels; golden fixture `tests/rig_golden/leg_cycles.ron` re-extracted
  byte-identical.

### Clean ranges and what is left
- Gate "GAME crossing <= 15 px": met at **no** angle (before v6 neither: 112-164 px median). The stretch gate
  (<= 30 %) is met everywhere (0), the grey / untextured gate everywhere (0 px), the right-pouch crossing is gone.
- The remaining crossings are sliding seams between rigid shells of one sculpted surface: the thigh-top band
  against the cuff along the leg opening, the band against its own liner (the 14 mm inset folds through the plate
  in tight concave spots) and walls meeting walls inside opened gaps. Next steps (not done): a smoothed, deeper
  liner; a 3-4 mm tuck of the cuff rim under the band (a real overlap); walls set back 1 mm per side.

## v7.1 pelvis (2026-12-10): hinged butt plates, tucked seams, closed shells, motor bezels

Round 2 of v7 (COORD review: the butt plate swung out from the glute at mid flex, toothed motor windows, crossings,
holes at deep flex). Script `scripts/pelvis_v71.py` on the v7 blend; LOG section "v7.1" has every step measured.
- **Butt plates hinge at their top edge** (`Hip_Plate_Back.<s>` head = the plate's top border, not the hip ball) and
  follow little: k flex 0.15 / abduction 0.05 / rotation 0.05 (below the user's 0.3..0.7 range on purpose: COORD
  allowed it where it measures better; the plate stays tight on the glute). **Side band** k 0.7 / 0.15 / 0.1 (flex
  inside the user range; abduction / rotation below it).
- **Real overlaps**: the cuff rim is tucked 3.5 mm under the band, the plates' borders 2.5 mm under the belt /
  centre (the butt plate also under the band). Original vertices of the cuff and plates move <= 3.5 mm there.
- **Closed shells instead of liners**: walls (double-sided, set back 1.5 mm), inner skins under every moving plate,
  inner shells under the belt and centre, cuff caps closing the thigh tube on the wall loop. Liners removed.
- **Motor windows**: closed bezel rings over the window edge (no teeth); drums 14 % smaller for clearance.
- Fill atlas re-textured by Meshy (task 01a25e25, 10 credits). Leg-only / arm-only glbs re-exported (`scripts/export_parts.py`).

| Gate (GAME, both legs) | v6 | v7 | v7.1 |
|---|---|---|---|
| crossing median flex / abd / rot, left (px) | 138 / 137 / 164 | 494 / 457 / 480 | 124 / 86 / 142 |
| crossing median flex / abd / rot, right (px) | 154 / 112 / 120 | 424 / 350 / 391 | 88 / 110 / 101 |
| see-through at flex 110 / 109 (px, gate 50) | 10 / 8 | 1,724 / 1,846 | 87 / 88 |
| band stretch max | 2.12 | 0 | 0 |
| grey / untextured px | 0 | 0 | 0 |
| clean range at <= 15 px | rest only | rest only | abd -3..1, rot -4..2 / -2..2, flex none |

## v7.2 pelvis (2026-12-10): drum always in its window, fills in the armour look, side band k, 80k budget

Round 3 (COORD: black glossy bulbs under the butt plates, ragged edges, torn side band at flex 60, motor drum missing
at abd 35 / rot 30). A HYBRID skinned-border version was built and measured first and rejected:
- band stretch 2.6-6.6 against the 0.30 gate;
- crossing 2-3x v7.1;
- see `_inspection_pelvis/v72_hybrid/RESULT.md`.

v7.2 keeps the v7.1 rigid plates. Script `scripts/pelvis_v72.py` on the v7.1 blend, then `scripts/pelvis_bake.py`;
LOG section "v7.2" has every step.
- **Motor**: stator on `Hip_Rot.<s>` (with its window); rotor on the new bone `Hip_Motor.<s>` (counter-spin = -flex,
  baked; JSON `hip_motor_v7.spin_bone`). The drum can no longer leave the window.
- **No black fills**: the hip ball, cuff caps, walls, skins, inner shells, window cups and bezels use the armour's own
  materials and maps (UVs projected from the armour they sit under; balls and caps: mirrored tiles of a plain
  cuff-texture patch). `Pelvis_Fill` (the glossy Meshy fill maps) removed.
- **Side band** k 0.85 / 0.5 / 0.1 (was 0.7 / 0.15 / 0.1). Butt plates unchanged (hinged, 0.15 / 0.05 / 0.05).
- **Budget** (new pelvis geometry <= 80k), 79,957 triangles (v7.1 had 137,105):
  - hip sockets (hidden inside the balls) deleted, balls decimated;
  - motor stators lose their never-visible faces, then are decimated to 4,700 per side (looks unchanged);
  - plate skins and inner shells kept whole (decimating them tripled the see-through).

### v7.2 verification (round 4, 2026-12-11)

Verifier `scripts/pelvis_verify.py` fixed first (LOG "A2"): the CLOSE see-through baseline was cast on a shifted 2-px
lattice (a CLOSE rest pose itself counted 1,768 px: the v7.1 / v7.2 CLOSE back numbers of round 3 were that artefact),
cycle frames now take their own pose with both hips at rest as baseline (Root motion counted 2,400 px), and the
drum_miss grid rides on the stator (in the rotor frame the static right pouch "hid" 0-697 samples as the hub spun).
v6 and v7.1 were re-measured with the same verifier (GAME). Both legs, every 2 deg, GAME = 24 views, CLOSE = 16 views;
cycles every frame (Loco_* also every half frame, GAME + CLOSE). CSVs: `_inspection_pelvis/v73/metrics/`.

| Gate | v6 | v7 (round 1) | v7.1 | v7.2 |
|---|---|---|---|---|
| G1 stretch max | 2.12 | 0 | 0 | 0 PASS |
| G2 GAME crossing median flex / abd / rot, L (px) | 140 / 125 / 161 | 494 / 457 / 480 | 124 / 86 / 142 | 78 / 49 / 110 |
| G2 same, R | 152 / 112 / 114 | 424 / 350 / 391 | 88 / 110 / 101 | 72 / 98 / 84 |
| G2 GAME crossing max L / R | 213 / 204 | 1,038 / 642 | 344 / 327 | 252 / 232 FAIL |
| G2 clean range <= 15 px | rot 0 | none | abd -3..1, rot -4..2 / -2..2 | abd -1 / -1..1, rot -4..4 / -2..2 |
| G3 GAME see-through max flex / abd / rot, L | 15 / 13 / 12 | 1,724 / 300 / 310 | 99 / 50 / 48 | 106 / 35 / 37 FAIL |
| G3 same, R | 17 / 15 / 14 | 1,846 / 657 / 139 | 110 / 77 / 54 | 110 / 73 / 38 FAIL |
| G3 CLOSE see-through max flex / abd / rot L / R | - | - | - | 452 / 144 / 168, 724 / 288 / 100 FAIL |
| G4 grey / untextured px | 0 (41 caps) | 0 | 0 | 0; but the black pouch-mount face (D2) and the hollow behind the thigh (D1) are seen: FAIL |
| G5 drum_miss | - | - | 2,289 (drum left the window) | 0 both sides, every sweep and combined pose PASS |
| G6 rest diff | - | 1.97 % vs v6 | - | 0.058 % vs v7.1 (max view 0.39 %) |
| G7 right pouch crossing | 28-884 px | 0 | 0 | 0 PASS |
| G8 glb | - | PASS | PASS | one skin 106 joints, <= 4 infl., sums 1 +- 1e-7, all 103 clips with plate + motor channels, JSON 0 mismatches, golden identical; vertex error 5.07 mm = loose stator vertices (no faces) |
| G10 budget (80k / 20k motor / 6k fill) | - | 36k motors | 137,105 | 79,957 / 7,110 / side skins 10,000 FAIL |
| G10 bake error (game / Blender) | - | 0.64 | 1.50 | 0.137 PASS / 2.15 FAIL |

Cycles (GAME crossing median / max, see-through max): Loco_Walk 149 / 263, 113; Loco_Run 119 / 178, 141; Loco_Sprint
135 / 221, 125; Walk 136 / 203, 111; Run 111 / 189, 143; Idle 89 / 142, 74; Crouch 425 / 456, 177; Kneel 296 / 359, 126;
Sit 449 / 449, 194; HighStep 230 / 270, 111; Land 319 / 319, 163; JumpTuck 403 / 411, 181. v6 on the same verifier
(Loco_Walk / Run / Sprint / Crouch): see `v73/metrics/v6_cyc.csv`.
Pictures: `_inspection_pelvis/v73/before/` (defects D1-D10 and the GAME / CLOSE views at 8 poses),
`v73/sheets/*_v72.jpg` (every spot x 16 poses x 3 directions at 2x / 4x / 8x), `v73/videos/*_v72.mp4`.
Defects found (LOG "B1"): D1 hollow + comb-tooth walls behind / below the flexed thigh, D2 black pouch-mount face on
the right cuff (every pose), D3 hole at the crotch at flex 30-60, D4-D5 cuff rim / side band biting the butt plate
past flex 90 / 30, D6-D7 slots at rotation / abduction, D8 stair-stepped seams, D9 window bore teeth at 8x, D10 torn
strips under the motor at flex 90-110.

## v7.3 pelvis (2026-12-11): pouch-mount face textured, cleanup, quarter-frame bake - NOT clean

Round 4. Script `scripts/pelvis_v73.py` on the v7.2 blend (default steps `clean,pouchcap`), then
`scripts/pelvis_bake.py --step 0.25`, exports, JSON, golden, part glbs, LODs; LOG "Round 4" has every step.
- **D2 fixed**: the right cuff / thigh carry a raised pouch-mount face (a planar cut, 11 mm proud) whose UVs sat on one
  dark texel; the v7 pouch move exposed it as a flat black panel in every pose. Its 553 faces now take planar UVs into
  the cuff's plain armour patch (same material): changed pixels' luminance 0.072 -> 0.156 (armour 0.14-0.18).
- **Cleanup**: loose stator vertices and zero-area cap faces removed (glb vertex error 5.07 mm -> 1.9e-7 m).
- **Bake**: follower keys every quarter frame in the blend (Blender playback 2.15 -> 0.31 deg); the glb samples integer
  frames (0.137 deg, unchanged size).
- **Tried, measured, rejected** (still runnable as optional steps, LOG "B2"): a ball-joint housing sphere about the hip
  pivot filling the gap behind the flexed thigh (the cuff itself sweeps through any static fill there: crossing x3-4,
  or nothing left once every crossing is excluded); smoothing the plate borders / wall bottoms against the comb teeth
  (crossing -8..-18 % but see-through +9-16 px, past 50); side band k_rot 0.2-0.3 / k_abd 0.4-0.7 (see-through > 50).
- Meshy: no task run this round (balance 2,047 read through the new v2 client); the one part with a quality case
  (the housing) was rejected on geometry before texturing.

| Gate (both legs, GAME 24 / CLOSE 16 views, every 2 deg) | v7.2 | v7.3 |
|---|---|---|
| G1 stretch | 0 | 0 PASS |
| G2 GAME crossing median flex / abd / rot L, R (px) | 78 / 49 / 110, 72 / 98 / 84 | same FAIL (<= 15 gate) |
| G2 clean range <= 15 px | abd -1 / -1..1, rot -4..4 / -2..2, flex none | same |
| G3 see-through max GAME flex / abd / rot L, R | 106 / 35 / 37, 110 / 73 / 38 | 106 / 36 / 39, 109 / 73 / 39 FAIL |
| G3 CLOSE see-through max L, R | 452 / 144 / 168, 724 / 288 / 100 | 452 / 144 / 168, 724 / 284 / 108 FAIL |
| G4 grey px / looked at | 0 / black pouch face + hollow behind thigh | 0 / pouch face fixed; hollow + comb teeth behind the flexed thigh remain FAIL |
| G5 drum_miss | 0 | 0 PASS |
| G6 rest diff | 0.058 % vs v7.1 | 0.097 % vs v7.2 (max view 0.36 %): the pouch face only PASS |
| G7 right pouch crossing | 0 | 0 PASS |
| G8 glb | vertex error 5.07 mm (loose verts) | one skin 106 joints, <= 4 infl., sums 1, 1.9e-7 m, all clips with plate + motor channels, JSON 0, golden identical PASS |
| G9 Rust | - | test 746 / dev 757 passed (1 ignored, not rig), clippy clean, architecture 57, mesh_lod 23 PASS |
| G10 budget / bake | 79,957; side skins 10k; 0.137 / 2.15 deg | 79,817; side skins 10k > 6k (FAIL, R8: not decimated); 0.137 / 0.31 deg PASS |

Combined poses (GAME crossing, see-through): both legs f60 a20 210 / 147, f90 r20 412 / 168 px.
Cycles (every frame + half frame, GAME + CLOSE; crossing median / max, see-through max GAME / CLOSE, drum): Loco_Walk
149 / 263, 113 / 480, 0; Loco_Run 118 / 178, 141 / 788, 0; Loco_Sprint 129 / 221, 123 / 772, 0 (v7.2: 149 / 119 / 135
median; its right drum 180-328 was the rotor-frame grid artefact, 0 with the stator grid). Leg_Cycle_* (GAME, every
frame): identical to v7.2 within 1 px (Walk 136 / 203, Run 111 / 189, Idle 89, Crouch 425, Kneel 296, Sit 449, HighStep
230, Land 319, JumpTuck 402 median crossing), drum_miss 0 in every frame (`v73/metrics/v73_cyc_leg.csv`).
What is left (pictures `_inspection_pelvis/v73/before/`, `after/`, `sheets/pair_v72_v73_*.jpg`): D1 the gap behind /
below the flexed thigh (hollow, planar cuff cap, comb-tooth band walls) from flex 30, visible at CLOSE, a dark patch of
a few px at the GAME camera; D3 crotch hole at flex 30-60; D4 / D5 cuff rim and side band biting the butt plate past
flex 90 / 30; D6 / D7 slots at rotation / abduction; D8 stair-stepped seams (4x); D9 window bore teeth (8x); D10 strips
under the motor at flex 90-110. Next steps that the measurements point to: a second side-band row split on the real
seam behind the motor (its own lower k), and rebuilding the band's border walls from a resampled smooth border
together with the neighbour's tuck (both sides of a seam at once, so no slit opens).

## Locomotion cycles (2026-12-09): Loco_Walk / Loco_Run / Loco_Sprint

Authored headless by `scripts/author_cycles.py` (Blender 5.3: `blender -b Sentinel_Rig.blend --python
scripts/author_cycles.py -- --save`), then exported with `scripts/export_rig.py` + `scripts/dedupe_glb.py`, then
`tests/rig_golden/extract.py` and `measure_clips.py`. Numbers from `Design/Research/01_human_locomotion.md`.

| Clip | Game speed | Keys (24 fps) | Cycle | Cadence | Stride (measured) | Duty | Bob | Trunk lean | Arms |
|---|---|---|---|---|---|---|---|---|---|
| `Loco_Walk` | 1.5 m/s | 23 | 0.958 s | 125 spm | 1.405 m | 0.58 | 60 mm | 2 deg | shoulder +-17, elbow 15-49 |
| `Loco_Run` | 4.0 m/s | 17 | 0.708 s | 169 spm | 2.765 m | 0.33 | 64 mm | 8 deg | shoulder 6+-30, elbow 90+-12 |
| `Loco_Sprint` | 6.5 m/s | 13 | 0.542 s | 222 spm | 3.417 m | 0.24 | 47 mm | 10 deg | shoulder 8+-42, elbow 88+-12 |

- Stance feet are planted and slide back under the body at the clip speed (measured on the skinned soles: walk
  1.463-1.468, run 3.887-3.920, sprint 6.305-6.310 m/s; 2-3 % under the design speed because the generator plants
  bone-space points of the foot / heel parts), roll onto the toes about the toe base joints (claws stay flat) in late
  stance; swing from the research joint curves; ballistic flight; Root carries the pelvis height and the trunk lean.
- Contacts: left at phase 0, right at 0.5 (by construction). Lowest skinned sole point: -14 mm (walk), -10 mm
  (run), -15 mm (sprint) in the toe roll; the in-game foot IK lifts planted feet onto the ground anyway.
- Duty factors are below the research's heavy values (run 0.40-0.42, sprint 0.28-0.30): with a 0.80 m hip-ankle
  leg the longer stance cannot be reached (IK error > 100 mm), see the motion LOG of 2026-12-09.
- Every bone is keyed every frame (driven helper / link / tuck / plate bones with their evaluated values); hands keep
  the relaxed pose. Knee flexion reaches 90 deg (run) and 115 deg (sprint) in swing, past the 74-79 deg where the
  rocker link meets the calf from the GAME camera (see "Knee" above).
- Contact sheets: `scripts/render_cycles.py` (not kept in the repo).

