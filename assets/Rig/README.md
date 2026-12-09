# Rig — Sentinel (shoulders, arms, legs)

One Blender work file holds the whole rigged character. The game loads `export/Sentinel_Rig.glb` (stage `sentinel_rig`)
for the player's Sentinel; the front end still uses the uncut `assets/Body`, `assets/Arms` and `assets/Legs` glTF parts. Older builds (shoulder pitch v1, shoulder ball v2 file,
arms v3 file, legs v4 / v5) were removed on 2026-12-07; the tracked ones are still in git history.

| File | What |
|---|---|
| `Sentinel_Rig.blend` | Body + shoulders (v2 rig) + both arms (v3) + both skinned legs (v6) in armature `Sentinel_Rig` (Git LFS, compressed). `Body_Torso` / `Body_Head` hang on the `Root` bone, so the whole body follows the root height offsets of the leg cycles. |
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

