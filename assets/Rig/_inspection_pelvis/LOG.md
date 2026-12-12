# v7 pelvis — work log (agent R, 2026-12-09/10)

Branch `phase2/rig` (from d3fe68e). Scripts: `assets/Rig/scripts/pelvis_*.py` (headless Blender 5.3 unless noted).
Backup of the v6 blend: `scratchpad/rig_R/backup/Sentinel_Rig_before_v7.blend` (not in the repo).
Coordinates: character faces -Y, Left = +X, metres (Blender); glTF = (x, z, -y).

## 3.1 Inventory of the pelvis region (before v7)

The whole pelvis armour (belt, buckles, crotch plate, butt plates, side and thigh-top plates, pouch stumps) was ONE
rigid mesh, `Body_Torso` (bone `Root`, 293,677 tris, 197,380 verts split at UV seams). The legs start at the
planar hip cut C0 (Legs manifest `Left_C0_hip`, point (±0.06, 0, -0.015), normal (±0.482, 0, -0.876)): the
`01_Hip` cuff (C0..C1) and `02_Thigh` were SKINNED Pelvis -> Hip_Half -> Hip_Rot over 4..160 mm below C0 (v6
deform band). What the user saw stretching is that cuff band (side, under the butt, front crease), not the torso.
Materials: armour `Material.001` / `Material.050` (Meshy atlas 2048), hip ball/socket `Joint_Metal_v3` (flat grey).

| Object | Parent / bone | Skin groups (vertex counts) | Verts | Tris | bbox min (m) | bbox max (m) | Materials |
|---|---|---|---|---|---|---|---|
| Body_Torso | Sentinel_Rig / BONE Root | - (rigid bone parent) | 197380 | 293677 | (-0.194, -0.171, -0.034) | (+0.192, +0.174, +0.662) | Material.050, Body_Armour_Torso |
| Belt_Pouch_Left | Sentinel_Rig / BONE Pelvis | - (rigid bone parent) | 4438 | 8872 | (+0.131, -0.058, +0.116) | (+0.206, +0.050, +0.228) | Material.001 |
| Belt_Pouch_Right | Sentinel_Rig / BONE Pelvis | - (rigid bone parent) | 9297 | 18586 | (-0.213, -0.100, +0.101) | (-0.112, +0.109, +0.227) | Material.001 |
| Left_01_Hip | Sentinel_Rig / OBJECT (Armature modifier) | Pelvis 7091, Hip_Half.L 5472 | 7091 | 14178 | (+0.027, -0.122, -0.055) | (+0.200, +0.099, +0.051) | Material.001 |
| Left_02_Thigh | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Rot.L 12819, Hip_Half.L 9894, Pelvis 3266 | 16094 | 32184 | (+0.030, -0.122, -0.239) | (+0.208, +0.099, -0.025) | Material.001, Joint_Metal_v3 |
| Left_Thigh_Strap | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Half.L 2069, Hip_Rot.L 1979, Pelvis 88 | 2069 | 4134 | (+0.039, +0.022, -0.143) | (+0.195, +0.099, -0.066) | Material.001 |
| Left_Hip_Ball | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Rot.L 4514 | 4514 | 9024 | (+0.042, -0.076, -0.085) | (+0.177, +0.060, +0.050) | Joint_Metal_v3 |
| Left_Hip_Socket | Sentinel_Rig / OBJECT (Armature modifier) | Pelvis 4514 | 4514 | 9024 | (+0.044, -0.074, -0.083) | (+0.175, +0.058, +0.048) | Joint_Metal_v3 |
| Right_01_Hip | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Half.R 5368, Pelvis 7012 | 7012 | 14020 | (-0.195, -0.122, -0.054) | (-0.026, +0.099, +0.054) | Material.001 |
| Right_02_Thigh | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Rot.R 13282, Hip_Half.R 10459, Pelvis 3696 | 16991 | 33978 | (-0.208, -0.123, -0.239) | (-0.029, +0.099, -0.023) | Material.001, Joint_Metal_v3 |
| Right_Thigh_Strap | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Rot.R 2333, Hip_Half.R 2443, Pelvis 108 | 2443 | 4882 | (-0.199, +0.024, -0.143) | (-0.039, +0.099, -0.064) | Material.001 |
| Right_Thigh_Pouch | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Rot.R 7505 | 7505 | 15006 | (-0.258, -0.087, -0.176) | (-0.186, +0.051, +0.056) | Material.001 |
| Right_Hip_Ball | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Rot.R 4514 | 4514 | 9024 | (-0.178, -0.078, -0.088) | (-0.042, +0.059, +0.048) | Joint_Metal_v3 |
| Right_Hip_Socket | Sentinel_Rig / OBJECT (Armature modifier) | Pelvis 4514 | 4514 | 9024 | (-0.176, -0.076, -0.086) | (-0.044, +0.057, +0.046) | Joint_Metal_v3 |
| Left_03_Knee_Housing_Upper | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Rot.L 20320 | 20320 | 40640 | (+0.084, -0.107, -0.332) | (+0.211, +0.064, -0.216) | Material.001, Joint_Metal_v3 |
| Right_03_Knee_Housing_Upper | Sentinel_Rig / OBJECT (Armature modifier) | Hip_Rot.R 18427 | 18427 | 36858 | (-0.210, -0.107, -0.331) | (-0.084, +0.064, -0.216) | Material.001, Joint_Metal_v3 |

| Bone | Parent | Head (m) | Deform |
|---|---|---|---|
| Root | None | (+0.0000, +0.0000, +0.0000) | True |
| Pelvis | Root | (-0.0001, -0.0087, -0.0187) | True |
| Hip_Flex.L | Pelvis | (+0.1095, -0.0078, -0.0176) | True |
| Hip_Abd.L | Hip_Flex.L | (+0.1095, -0.0078, -0.0176) | True |
| Hip_Rot.L | Hip_Abd.L | (+0.1095, -0.0078, -0.0176) | True |
| Hip_Flex.R | Pelvis | (-0.1097, -0.0096, -0.0198) | True |
| Hip_Abd.R | Hip_Flex.R | (-0.1097, -0.0096, -0.0198) | True |
| Hip_Rot.R | Hip_Abd.R | (-0.1097, -0.0096, -0.0198) | True |
| Hip_Flex_H.L | Pelvis | (+0.1095, -0.0078, -0.0176) | True |
| Hip_Abd_H.L | Hip_Flex_H.L | (+0.1095, -0.0078, -0.0176) | True |
| Hip_Half.L | Hip_Abd_H.L | (+0.1095, -0.0078, -0.0176) | True |
| Hip_Flex_H.R | Pelvis | (-0.1097, -0.0096, -0.0198) | True |
| Hip_Abd_H.R | Hip_Flex_H.R | (-0.1097, -0.0096, -0.0198) | True |
| Hip_Half.R | Hip_Abd_H.R | (-0.1097, -0.0096, -0.0198) | True |

- `Pelvis` is never rotated by any of the 103 actions (only Root translation / small Root rotations in the
  `Loco_*` clips; Pelvis scale keys = 1): Pelvis is rigidly equivalent to Root in every clip. The game does not
  drive Pelvis either (`src/sdk/animation`: foot IK moves Root).
- Caps: the torso has flat planar caps (exact reversed copies of the part-split caps): both leg openings (C0,
  510 / 516 faces) and the three belt-pouch stumps (374 + 261 + 383 faces). The "grey untextured flat card" of the
  user's picture 46 is the stump cap of the right BACK belt pouch (its UVs hit a light-grey atlas texel; front
  pouch stump caps are dark). In the game it is hidden behind the pouch; it shows when the pouch is hidden.
- The sculpted round boss with a red dot on the cuff side (the "hip joint" look of pictures 43/44) sits ~60 mm
  above the rig's hip flex axis; the rig pivot (0.1095, -0.0078, -0.0176) is at the bottom of the torso.

## 3.2 Before pictures (before/, 198 EEVEE renders 1280x720, contact sheets sheets/before_*.jpg)

Rest + Hip_Flex -25/30/60/90/110 + Hip_Abd 35 + Hip_Rot ±30 (both legs, mirror-symmetric) + the deepest Hip_Flex.L
key of Loco_Walk (34 deg) / Loco_Run (64.5) / Loco_Sprint (70.7) / Crouch (100) / Kneel (90) / Sit (90) /
JumpTuck (110), 10 named views at 1.4 m, 30 deg FOV (arms hidden: they hang over the hips) + 30 zoom crops
(13 deg FOV) + 8 GAME views of Loco_Walk. Looked at every sheet and the zoom sheet:
- butt (zoom_butt_*): flex 60 pulls the cuff band under the butt down like rubber (the plate seams curve and
  widen); -25 compresses it into the butt bottom; abd 35 skews the band sideways.
- side (zoom_side_L_*): the cuff side plates bend around the boss; flex 60 stretches the band between torso rim and
  thigh (seams fan out), rot 30 twists it.
- front crease (zoom_front_crease_L_*): flex 60 folds the thigh-top plates into the crotch plate edge.
- right pouch (zoom_pouch_R_*): at abd 35 the pouch top cuts into the cuff (v6 known crossing), rot 30 too.
- belt / plates: the torso part (belt, buckles, butt plates) never moves: all deformation is in the leg band.
- Measured (pelvis_verify.py, metrics/before_*.csv; GAME = 24 views 3.5511 m, CLOSE = 16 views 1.4 m):
  see the tables in "7 Verification" (before columns).

## 3.3 Cut lines (plan/)

Method (seam-exact, no straight lines): groove score s per welded vertex = umbrella vector . normal / mean edge
length, smoothed twice (+ = concave). `pelvis_plates.py`: watershed of s (markers = components of s < -0.01 with
>= 15 vertices, priority flood into higher s) -> 86 plates whose borders meet on the groove ridges
(plan/plates_*.png with labels). `pelvis_zones.py`: zones = whole plates chosen from the labelled renders; the
narrow spine channel between the butt plates is cut per 2 mm slice at its two groove ridges. `pelvis_refine.py`:
every zone border is re-routed by a shortest path along mesh edges in a 7 mm corridor, cost = length x
(1 + 12 (1 - s / local max)), faces re-assigned on each side.
- Zones: TORSO (upper torso, stays Body_Torso on Root), BELT (belt strap, 6 buckles, the bolt / hanger plates under
  the belt and the large upper side plates, the pouch stumps -> Pelvis_Belt on Pelvis), CENTRE (crotch plate,
  crotch bridge to the back, lumbar plate, spine channel, tailbone -> Pelvis_Centre on Pelvis), per side SIDE
  (thigh-top plate band wrapping front -> side -> lower back, the front strips outside the red line) and BACK
  (the two butt plates incl. the upper butt plate).
- Front borders: from under each side buckle down the crotch plate edge to the leg opening = the user's red lines
  of picture 45 (plan/cuts_front.png vs picture 45: same start under the buckle's lower inner corner, same end at
  the opening's inner corner).
- Groove-bottom share of the border vertices (s > 0.005 and s >= 0.7 x the max within 3 mm): 64.7 % (watershed
  borders, face majority, zigzag) -> **91.8 %** after refine (target >= 85 %); offset to the nearest groove-bottom
  vertex: mean 0.15 mm, p95 1.36 mm, max 5.58 mm; per border pair 84.5-99.3 % (metrics/cutstats.json).
- Cuts take whole faces only (no face is split, no vertex created or moved).

## 3.4 PLAN

1. Split Body_Torso by zones (whole faces) into Body_Torso / Pelvis_Belt / Pelvis_Centre / <Side>_Hip_Plate_Side /
   <Side>_Hip_Plate_Back; delete the caps that stop being interfaces (torso leg caps, cuff top caps, pouch caps).
2. Bones Hip_Plate_Side.<s>, Hip_Plate_Back.<s> (children of Pelvis, rest = Hip_Flex.<s>: head on the hip pivot,
   same axes); rule: world delta = R_flex(k_f f) R_abd(k_a a) R_rot(k_r r) about the rest hip axes.
3. Cuff 01_Hip, 02_Thigh, Thigh_Strap rigid on Hip_Rot (no skin band at all -> stretch 0).
4. Fills: walls inside every moving cut edge (10 mm + 6 mm lip), liners behind the moving plates (14 mm inset),
   hip ball / socket (concentric spheres, never cross) textured; one UV atlas, Meshy retexture.
5. Hip actuators: blockout -> Meshy multi-image-to-3d (meshy-7.5, 4k geometry) -> retexture in the armour style ->
   decimate, split stator (Pelvis) / rotor (Hip_Flex), on the flex axis in a round window of the cuff with a
   socket cup behind it.
6. Right thigh pouch: 45 mm down the thigh axis (below the torso plates' reach).
7. k search (0.0-0.7; GAME crossing + gap px, per plate and per axis), bake, JSON, export, verify, README, HANDOFF.

## 5 Build (what was done, in order; every step a script, the whole chain reruns from the v6 blend in ~3 min)

`pelvis_build.py` (zones3) -> `pelvis_fills.py` -> `pelvis_fill_uv.py` -> [Meshy] -> `pelvis_motor.py` ->
`pelvis_fill_material.py` -> `pelvis_bake.py` (K.json) -> `pelvis_nolip.py` -> `export_rig.py` + `dedupe_glb.py`.
- Split (5.1): Body_Torso 293,677 faces -> Body_Torso 200,509 (upper torso, Root), Pelvis_Belt 44,202,
  Pelvis_Centre 10,234 (both Pelvis), Left/Right_Hip_Plate_Side 13,773 / 13,724, Left/Right_Hip_Plate_Back
  4,582 / 4,609; caps deleted: torso leg caps 510 + 516, pouch stump caps 1,018, cuff top caps 524 + 521, belt pouch
  attachment caps 382 + 651. Whole faces only: no vertex created or moved (max offset of the cut = 0; the border
  follows mesh edges whose vertices are 91.8 % groove-bottom vertices, see 3.3).
- Bones (5.2): Hip_Plate_Side/Back.<s>, rest = Hip_Flex.<s> (head (+-0.1095.., -0.0078.., -0.0176..)), props
  follow_of / k_flex / k_abd / k_rot / clamp_deg / rule.
- Weights (5.3): 01_Hip, 02_Thigh, Thigh_Strap: one group Hip_Rot.<s> = 1.0 on every vertex (the v6 band is gone,
  no skinned band left anywhere in the pelvis -> stretch 0). The thigh strap is rigid too (no fabric band needed:
  it sits below the cuff and moves with the thigh).
- Fills (5.4, D5): walls inside every open border of the moving pieces, of the belt / centre where they meet a
  moving piece, and of the cuff top rims (10 mm straight inward); liners behind the moving plates (both plates of a
  side + a 15 mm band of the fixed neighbours, 14 mm inward, 6,000 tris per side, bone Pelvis); hip ball / socket
  (v5 spheres about the pivot: they never cross whatever the hip pose) re-materialled. One smart-UV atlas for all of
  them, Meshy retexture with original UVs (LEDGER #3) -> material Pelvis_Fill (base / metallic / roughness / normal
  2048). The first build also had a 6 mm lip at the wall bottom; on the textured close-ups the lips followed the
  face zigzag of the borders and read as saw teeth in opened gaps (zoom/after_zoom_all.jpg of commit 4c675ba,
  butt flex 60) -> removed (`pelvis_nolip.py`), walls kept.
- Motors (D3): Meshy actuator (LEDGER #1, #2), decimated to 18,000 tris (stator 17,125 + rotor 875 per side),
  scaled to r 35 mm, axis on the measured hip flex axis (Hip_Flex X axis through the pivot), front face 4 mm under
  the cuff surface where the axis leaves it (left 89.0 mm, right 83.6 mm from the pivot). Stator on Pelvis, rotor on
  Hip_Flex (spins exactly about the drum axis). Window in the cuff: whole faces within 36.5 mm of the axis removed
  (01_Hip 631 / 218, 02_Thigh 336 / 149 faces L / R) + a socket cup (wall + bottom disc, fill material) whose bottom
  stays 66.5 mm from the pivot, outside the hip socket sphere (r 62 mm); the drum was squashed axially behind its
  front 6 mm to fit the cup (L 37.9 -> 16.5 mm, R -> 11.1 mm). Right motor = left motor mirrored, so they match.
  Not used: rotor on Hip_Rot (brief 5.3): with abduction / rotation it would tilt out of the stator; Hip_Flex is
  the rig's flex link.
- Pouches (D4): the belt pouches stay separate rigid objects on Pelvis; both caps of each pouch / stump interface
  deleted, so the pouch meets its stump directly (rim match <= 0.049 mm, no card). Right_Thigh_Pouch moved 45 mm
  down the thigh axis (C1 normal): its top is now below the torso plates' reach (it is on Hip_Rot like the cuff it
  overlaps, so that overlap never changes).
- Clearance carves (5.5): none made.
- Bake (5.6): plate keys (LINEAR quaternions) at every frame of every one of the 103 actions (32,288 keys per
  channel); worst half-frame slerp vs rule 0.64 deg (Leg_Cycle_Run, Hip_Plate_Side.L, frame 11.5; > 0.5 gate only
  in the fastest frames of Leg_Cycle_Run): the live follower in the game removes it (HANDOFF). Root keys untouched
  (5.7: feet unchanged, 0 mm sink as v6).

## 6 k search (D2)

Left leg, GAME 24 views, 21 poses (flex -25..110 / 15, abd -15..35 / 10, rot -30..30 / 15), both plates and all
three axes at the same k; per run the crossing px is split by plate (pairs with a side / back plate) and the gap
px = fill surfaces + back faces seen (metrics/k_search.json):

| k | crossing px (side + back) | gap px | score |
|---|---|---|---|
| 0.0 | 4,572 | 42,481 | 47,053 |
| 0.1 | 8,824 | 54,060 | 62,884 |
| 0.2 | 9,957 | 68,895 | 78,852 |
| **0.3** | **10,854** | **83,485** | **94,339** |
| 0.35 | 11,423 | 92,053 | 103,476 |
| 0.4 | 11,641 | 100,160 | 111,801 |
| 0.45 | 11,413 | 107,048 | 118,461 |
| 0.5 | 11,465 | 113,306 | 124,771 |
| 0.55 | 11,280 | 119,061 | 130,341 |
| 0.6 | 11,169 | 124,307 | 135,476 |
| 0.65 | 11,237 | 129,121 | 140,358 |
| 0.7 | 11,305 | 133,650 | 144,955 |

Chosen: k = 0.3 for flex, abduction and rotation, both plates, both sides (best score inside the user's 0.3..0.7
range on every axis; per-axis minima also at 0.3). Below the range k = 0 (plates fixed) scores lower still: the
dominant crossing is the thigh-top band against the cuff along the leg opening, which a plate k only moves between
the belt seam and the cuff seam; a second row (D2) would not remove it either, so no row split was made.

## 6.x Data and export

- `pelvis_json.py`: `hip_plates_v7`, `hip_motor_v7`, `v7_notes` added to both leg JSONs; every old field
  identical after reload; `--check` vs the scene: 0 mismatches (plate heads, k, parents, parts and their bones,
  motor parts, v6 bone heads).
- `export_rig.py` + `dedupe_glb.py`: 159 -> 15 textures, 55 -> 7 materials; `pelvis_glb_check.py`
  (metrics/glb_check.json): 1 skin of 104 joints, JOINTS_0 / WEIGHTS_0 only, <= 4 influences, weight sums 1 +- 1e-7,
  every v7 node on the expected joint, all 103 animations have plate channels. `pelvis_glb_verts.py`: max vertex
  distance glb <-> blend over 30 pelvis / leg objects at rest, Loco_Walk f6, Leg_Cycle_Crouch f9 = 1.8e-7 m
  (metrics/glb_vertex_check.txt; the first check found 1-1.8 cm on the motors = loose vertices left by the
  stator / rotor split, removed from the blend and the script).
- Golden: `python -I -B tests/rig_golden/extract.py` -> leg_cycles.ron byte-identical (163,422 bytes).
- Rust tests: not run (disk, see HANDOFF_M.md); part viewer: syntax-checked, self test left for COORD.

## 7 Verification

Metric (`pelvis_verify.py`): region = meshes with triangles in the pelvis box (arms excluded); crossing = pixels
whose first hit is a triangle of a pair of objects that are not one rigid body and intersect now but not at rest,
counted only within 3 mm of the other triangle (the visible crossing line); back = back faces seen that were not
seen at rest (see-through into a hollow); grey = flat untextured materials; cap = raw planar caps; stretch = max
|edge / rest - 1| of skinned band edges. Before = the v6 backup, same metric (GAME, 5 deg steps); after = the final
blend (GAME, 2 deg steps, both sides; cycles every frame; CLOSE every 10-15 deg, left).

| Test | before: crossing med / max px, back max, stretch | after: crossing med / max px, back max, grey, stretch |
|---|---|---|
| Hip_Flex.L -25..110 | 138 / 202, 10, 2.12 | 494 / 721, 1,724, 0, 0 |
| Hip_Abd.L -15..35 | 137 / 169, 10, 0.67 | 457 / 1,038, 300, 0, 0 |
| Hip_Rot.L -30..30 | 164 / 190, 2, 0.40 | 480 / 805, 310, 0, 0 |
| Hip_Flex.R | 154 / 192, 10, 2.17 | 424 / 642, 1,846, 0, 0 |
| Hip_Abd.R | 112 / 127, 8, 0.63 | 350 / 468, 657, 0, 0 |
| Hip_Rot.R | 120 / 155, 8, 0.40 | 391 / 405, 139, 0, 0 (first 9 poses -30..-14; run stopped) |

Top crossing pairs after (left sweeps, px summed): Hip_Plate_Side | Hip_Liner 7,610; Hip_Plate_Side_Fill |
01_Hip 5,903; Hip_Plate_Side | 01_Hip 4,700; Hip_Liner | 02_Thigh 2,090; Hip_Plate_Side | 02_Thigh 1,962;
Hip_Plate_Back | Pelvis_Centre_Fill 1,483.

Gates 7.3:
- stretch <= 30 %: PASS everywhere (0; before 212 % at flex 110).
- GAME crossing <= 15 px: FAIL at every angle (before: FAIL too, 112-164 px median). Clean range: [0, 0].
- no see-through / grey / untextured cap: grey 0 and raw caps <= 7 px in every pose (PASS for grey); back-face
  px (looking into a hollow past the fills) up to 1,724 at flex 110 (between the thigh and the torso, where the
  fills end): FAIL as a strict gate.
- rest look: PASS (only the intended pouch move and motors change, 1.97 % of character px, after/rest_diff_close.jpg).
- right-pouch crossing gone: PASS (no Right_Thigh_Pouch pair in any pose).
Looked at: after/zoom_*.jpg, zoom/after_zoom_all.jpg, zoom/before_after_zoom.jpg, zoom/after_butt_flex60_x2.png
(liner and walls fill the opened butt gaps; the lips' saw teeth are gone; thin wall ribs remain visible edge-on at
the side plate borders), zoom/before_flip_motor_side_rest_x3.png, sheets/before_after_*.jpg.
- MOTOR FIX: that x3 zoom showed a plain dark disc: `pelvis_motor.py` had picked the drum's front by the axial
  reach of its central vertices and put the Meshy model's flat back outward. `pelvis_motor_flip.py` turns both parts
  180 deg about a perpendicular axis through the drum mid-plane (same slab, same axis; rotor still spins on the flex
  axis); zoom/after_motor_flipped_x2.png: rim bolts, six spokes, hub with the red light now face out. The window
  rim still shows the whole-face zigzag of the cut as small teeth (not fixed). The sweep metrics above were taken
  before the flip (the drum occupies the same slab, so its crossings are unchanged).

Not measured after (time: every verifier pose took 25-40 s with four Blender processes and the other agents'
builds sharing the PC): the cycles (Loco_*, Leg_Cycle_*) and the CLOSE views; Hip_Rot.R only -30..-14. The cycle
behaviour is shown in videos/ (GAME + CLOSE, before / after) instead. Raw rows: metrics/before_sweeps_game.csv,
metrics/after_sweeps_game.csv; per test: metrics/summary.json.

## v7.1 (round 2, COORD review: floating butt plates, toothed windows, crossings, holes)

Script `pelvis_v71.py` on the v7 blend (then `pelvis_fill_uv.py` -> Meshy retexture 01a25e25 -> `pelvis_fill_material.py`
-> `pelvis_bake.py` K71.json -> exports). Each change was measured with the 7.3 harness (left leg, 21 poses, GAME):

| Step | crossing median flex / abd / rot (px) | see-through at flex 110 (px) |
|---|---|---|
| v7 (2 deg sweeps) | 494 / 457 / 480 | 1,638 |
| butt plates hinged at their top edge + cuff tuck 3.5 mm + liners removed (back k 0.1..0.3) | 536..544 / 606..666 / 619..623 | ~850 |
| fixed torso leg cap tried (band crossed it, 3,050 px) -> dropped; rim walls 2.5 mm | 378 / 318 / 331 | ~740 |
| plates tucked 2.5 mm under belt / centre (back also under the band) | 344 / 299 / 292 | ~640 |
| belt walls 3 mm, drum radius x0.91, side flex k 0.3 / 0.6 / 0.85 | 294..204 / 252 / 260 | ~680 |
| thin (0.5 mm) plate skins near the cuff rim, k side 0.7/0.15/0.15 back 0.15/0.05/0.05 | 115 / 105 / 163 | 587 |
| wall loops closed, cuff caps built on the wall loop | 128 / 125 / 174 | 109 |
| drum x0.86, side rot 0.1 | 109 / 118 / 156 | 114 |
| belt / centre inner shells, double-sided walls and window cups (FINAL) | 100 / 98 / 162 | 74 |
| same, side flex k 0.5 / 0.3 (checked) | 190 / 228 | 103 / 87 |

Final rig (both legs, 2 deg sweeps, metrics/v71_*.csv): crossing median L 124 / 86 / 142, R 88 / 110 / 101 px
(v7: L 494 / 457 / 480, R 424 / 350 / 391 -> 3.4x-5.3x lower); see-through at flex 109: L 87, R 88 px (v7 1,724 /
1,846 at 110; gate 50 not met); stretch 0; grey 0. Clean range at <= 15 px: Hip_Abd -3..1, Hip_Rot -4..2 (L) /
-2..2 (R), Hip_Flex none (the pairs crossing near rest are the walls / tucked edges sliding at the seams).

- (a) Butt plate hinge: `Hip_Plate_Back.<s>` head moved to the centroid of the plate's top 12 mm of border vertices
  (L (0.059, 0.1148, 0.133), R (-0.0582, 0.1152, 0.1331)); children kept in place. The plates now stay on the glute
  (v71/triptych_butt_flex60.jpg). (b) per-axis k: back 0.15 / 0.05 / 0.05 (0.1..0.3 flex measured the same within
  1 %; the lower abd / rot keep the plate still when the leg turns). (c) clamp: not needed (k small).
- Side band: flex k 0.7 halves the relative turn at the cuff seam (main crossing source), abd 0.15, rot 0.1. Visual
  trade-off: at flex 60 with both legs flexed the band drops away from the hinged butt plate and its whole-face
  border (small zigzag) shows at the 13 deg zoom (v71/triptych_zooms.jpg); at k 0.3 the gap is smaller but
  crossing x2.
- Tucks (the requested 3-4 mm overlap): cuff rim 3.5 mm inward over 25 mm, plate borders toward the belt / centre
  (and the back plate under the band) 2.5 mm over 20 mm. This moves original vertices of the cuff and the plates by
  <= 3.5 mm (rest look: a slightly deeper groove at these seams; see rest diff below).
- Walls: 10 mm (fixed / moving seams), 0.5 mm on the plates' leg-opening rim, 2 mm on the cuff rim, belt 3 mm,
  centre 5 mm; inner edge set back 1.5 mm into the own piece; double-sided (seen from both sides when an edge
  lifts). Skins: every moving plate is a closed shell (skin 10 mm under it, 0.5 mm near the cuff rim). Belt and
  centre have inner shells (1.5 mm, 6,000 / 3,000 tris). Cuff caps close the thigh tube exactly on the wall loop,
  minus the part inside the hip spheres. Liners removed (they folded through the plates: top crossing pair of v7).
- Motor windows: a closed bezel ring (r 33.5..41 mm, profile ray-cast on the cuff, 1,536 tris) hides the whole-face
  teeth (v71/triptych_motor_side.jpg); drum radius x0.86 for clearance at abduction / rotation.

### v7.1 verification (the parts skipped in v7)
- Sweeps, both legs, every 2 deg, GAME (metrics/v71_sweeps_L.csv, v71_sweeps_R.csv): numbers above; full right
  Hip_Rot -30..30 now included (median 101 px).
- CLOSE (16 views, 1.4 m, every 15 / 10 / 10 deg, both legs; metrics/v6_close.csv, v71_close.csv): crossing median
  v6 / v7.1 = flex L 714 / 438, R 758 / 406; abd L 660 / 470, R 460 / 538; rot L 820 / 620, R 464 / 616 px
  (x4 sampled, 0.05-0.075 % of ~825k region px for v7.1). CLOSE back-face max v6 1,256-1,500 / v7.1 1,760-2,216.
- Cycles (every 2nd frame, GAME; metrics/v6_cycles.csv, v71_cycles.csv), crossing median v6 / v7.1: Loco_Walk
  418 / 188, Loco_Run 595 / 189, Loco_Sprint 471 / 204, Walk 276 / 144, Run 365 / 180, Idle 282 / 91, Crouch 528 /
  607, Kneel 558 / 361, Sit 592 / 521, HighStep 202 / 238, Land 603 / 288, JumpTuck 516 / 579. The cycle back-face
  counts (v6 5,768-7,198, v7.1 2,513-2,886, HighStep 75 / 107) are dominated by the Root moving the whole body
  against the rest baseline (cracks seen from other angles), not by the hips; they are listed, not gated.
- Export round trip after the motor flip and v7.1: `pelvis_glb_verts.py` over 36 objects x 3 poses (rest, Loco_Walk,
  Crouch): max 1.8e-7 m (metrics/glb_vertex_check.txt). glb: one skin of 104 joints, <= 4 influences, every clip
  has plate channels, 159 -> 15 textures, 55 -> 7 materials (metrics/glb_check.json). Leg-only / arm-only glbs
  re-exported with `scripts/export_parts.py` and deduped (legs 12 -> 9 textures, arms 75 -> 6). Golden fixture
  re-extracted: byte-identical.
- Bake error: the half-frame slerp of the baked keys vs the rule is up to 1.50 deg (Leg_Cycle_Run, side plate at
  k 0.7) - above the 0.5 deg target. Documented: the live follower in `RigStage::Followers` (HANDOFF_M.md)
  evaluates the rule every frame and removes it; the exporter only samples integer frames.
- Rest look: the tucks deepen the seams at the cuff and plate borders by <= 3.5 mm and the bezels add a ring at
  each motor; everything else unchanged.

## v7.2 (2026-12-10, COORD round 3)

COORD (v71/triptych_*): black glossy bulbs under the butt plates, ragged plate edges, a torn side band at flex 60,
and the motor drum missing at abd 35 / rot 30.

### Tried first: HYBRID skinned borders (rejected, commit 5ed9f4a, v72_hybrid/RESULT.md)
One skinned `Pelvis_Armour` on the unsplit v6 surface, plates rigid inside, 25 / 60 mm smoothstep zone fields into
the neighbours and the cuff: band stretch 2.6 at flex 35, 6.6 at flex 95 (gate 0.30), crossing medians 153 / 302 /
293 px. A skinned band between parts that turn by dtheta about an axis r away stretches ~ dtheta x r / band; at the
leg opening r ~ 0.10 m, so <= 30 % needs dtheta < 5 deg. Smeared, streaked plates at flex 90 / 110.

### What v7.2 does instead (`scripts/pelvis_v72.py` on the v7.1 blend, then `pelvis_bake.py`)
- Diagnosis by false-colour renders (every fill / armour piece in its own flat colour):
  - the black bulb = the hip BALL (`<S>_Hip_Ball`, Hip_Rot, glossy Pelvis_Fill), not a shell;
  - the torn band behind the motor = `<S>_Hip_Plate_Side`, whose back edge lags the cuff at k_flex 0.7;
  - the empty window = the drum on Pelvis while its window is on the cuff (Hip_Rot).
- **Motor**: stator -> `Hip_Rot.<s>`; rotor -> new bone `Hip_Motor.<s>` (child of Hip_Rot, local +Y = the rest flex
  axis), local rotation = R(+Y, -flex pose angle), baked in every clip. Rest positions unchanged (<= 3e-8 m). New
  verifier gate `drum_miss`: rays straight down the drum axis on a 1 mm grid over the drum face (r 27 mm, 2,289
  samples); a sample whose first hit is in front of the rotor face (an occluder) or nothing counts.
  The first version also counted hits on the window cup behind the hub spokes; those are seen between the spokes,
  not hidden, so they are excluded.
- **Fills in the armour look**:
  - Every former Pelvis_Fill object takes the armour material it sits under (Material.050 / Body_Armour_Torso /
    Material.001). Corner UVs = the armour UV at the nearest armour point; across atlas-island seams, the affine map
    of the triangle under the face centre.
  - The round inner parts (hip ball, cuff caps) use mirrored tiles of the largest plain square of the cuff's biggest
    UV island (side 0.016 UV), laid on a sphere about the hip pivot at the armour texel density (0.46 UV/m). That
    gives a coherent armoured ball, no atlas mosaic.
  - Tried and dropped: per-face UV transfer (a mosaic of atlas islands on the ball); a Cycles bake of the armour
    into the fill atlas (colour alone: a flat dark ball; baked normals: speckled).
  - Pelvis_Fill and its Meshy maps are removed (glb: 6 materials, 12 textures).
- **Side plate k** 0.7 / 0.15 / 0.1 -> 0.85 / 0.5 / 0.1. Left leg, GAME crossing median flex / abd / rot:
  - side 0.7 / 0.15 / 0.1: 100 / 72 / 122;
  - side 0.85 / 0.15 / 0.1: 66 / 72 / 122;
  - side 1.0 / 0.15 / 0.1: 82 / 72 / 122;
  - abd at k_abd 0.3: 56.5, at 0.5: 50.5. At k_abd 0.15 the band covered 23 drum samples at abd 35; at 0.5, none.
  - Back plates unchanged: 0.15 / 0.05 / 0.05.
- **Budget** (brief 4.3: new pelvis geometry <= 80k triangles, motor <= 20k per side, each fill <= 6k).
  v7.1 had 137,105, over the budget, which round 2 did not report.
  - Hip sockets deleted: closed spheres concentric with the hip balls (centres 0.00 mm apart), 2 mm smaller, so
    inside the ball at every pose (2 x 9,024).
  - Balls decimated 9,024 -> 1,900.
  - Each stator: the faces no ray can leave past the Hip_Rot-rigid parts (cuff, thigh, cups, bezel, cap, ball,
    strap: same bone, so lossless for every pose) deleted (2,634 L / 3,608 R of 17,125). The rest welded at
    0.1 mm (the decimated Meshy mesh was a triangle soup) and collapsed to 4,700 triangles, UV seams kept, sharp
    edges above 30 deg. The close renders are indistinguishable from the full motor.
  - Total 79,957: fills 68,809 + motors 11,148.
  - NOT decimated: plate skins and inner shells. Decimating them (even with borders and the < 5 mm thin parts
    locked) raised the see-through at flex 35-110 from ~90 to 226-367 px; re-orienting the faces made it worse.
- Kept from v7.1 on purpose: the rim walls (without them see-through at flex 95 / 110 rose from ~100 to 410 / 387
  px) and the plate skins (without them the see-through rose to 1,350).
- Verifier: see-through no longer counts a triangle with a coincident opposite twin (double-sided walls / cups: the
  BVH returns either twin). Only 43 such triangles exist, so the old numbers barely move.

## Round 4 (agent R, 2026-12-11): rescue v7.2, integrate, polish v7.3

Brief: `docs/agent_runs/2026-12-11_rig_R/BRIEF.md`. Scratch: `_scratch/rig_R2/` (next to the worktrees).

### Reading notes (one line per file)
- `CLAUDE.md`: Sentinel = rigged glb + LOD file (mesh_lod; base meshes hidden in game), clips key every bone, Rust/assets/config are not mine; fmt/clippy/build before commits.
- `tests/architecture.rs`: src-only rules (layers, crates, no blanket allows, mod.rs, 600 lines); the rig files are not scanned.
- `rustfmt.toml` (width 120), `clippy.toml` (test allowances), `.gitattributes` (blend / glb LFS; jpg / mp4 / csv not LFS), `.gitignore` (no `__pycache__` rule yet).
- `assets/Rig/README.md`: v6 legs (skin band 4..160 mm, stretch 0.0185/deg), v7 (split, k 0.3, 494/457/480 px), v7.1 (hinged butt k 0.15/0.05/0.05, side 0.7/0.15/0.1, 124/86/142 L, see-through 87/88), v7.2 text with GATE_TABLE_PLACEHOLDER (never filled).
- `_inspection_pelvis/LOG.md`: all 358 lines; verifier definitions (cross within 3 mm, back = new back faces, drum_miss grid r 27 mm 2,289 samples), k searches, v7.1 / v7.2 steps.
- `HANDOFF_M.md`: plate rule + JSON keys, Hip_Motor.<s> k_spin -1, motor parents, Rust not run, LOD stale.
- `meshy/LEDGER.md`: 4 tasks, balance 2,047, v1 endpoints, meshy-7.5 geometry, meshy-7 texture.
- `v72_hybrid/RESULT.md`: skinned borders stretch 2.6-6.6 (gate 0.30) - not to be retried (R8).
- `leg_*_joints.json`: `hip_plates_v7` (side 0.85/0.5/0.1, back 0.15/0.05/0.05, back hinge), `hip_motor_v7` (spin bone), `helpers_v6`, `deform_bands_v6`, `followers` unchanged.
- Scripts: `pelvis_common` (pose / camera / rule helpers), `pelvis_v71` (hinge, tucks, walls, skins, caps, bezels), `pelvis_v72` (motor bones, armour UVs on fills, budget), `pelvis_bake` (integer-frame LINEAR keys, half-frame error print), `pelvis_verify` (BVH per-pixel metrics, GAME 24 / CLOSE 16 views, drum_miss with rest baseline), `pelvis_views`, `pelvis_sheet`, `pelvis_video`, `pelvis_glb_check`, `pelvis_glb_verts`, `pelvis_restdiff`, `pelvis_meshy` (key only inside Blender), `pelvis_json` (+ `--check`), `export_rig` (force sampling, frame step 1), `export_parts`, `dedupe_glb`; build-chain scripts of v7 (`pelvis_build/fills/fill_uv/motor/...`) skimmed.
- Game side (on `infra/integration`, read only): `rig/asset.rs` (parse + validate leg JSON; unknown fields ignored), `rig/follow.rs` (helpers + knee link live, NO plate / motor rule yet), `sentinel.rs` (clips driven by seeks: between-key interpolation is what the player sees), `player/lod.rs` + `player_lod.ron` (LOD0..3 80k/28k/9k/4.6k + shadow; binds by joint name), `tools/mesh_lod` (sentinel / dedupe; test fails while stale), `lod_spec.ron`.
- `Design/Research/07`: dielectric paint 30-50 sRGB min, bare steel metallic 1 ~196 sRGB, dark backing (40 sRGB, rough 0.6) behind gaps, texel density, LOD budgets.
- Reference pictures 42-47 looked at: belt + 3 buckles + crotch plate (42/47), side boss and thigh cuff (43/44), red cut lines along the crotch plate (45), two butt plates with centre seam (46).

### State found
- `git status`: modified README, Sentinel_Rig.blend (2026-12-09 23:36), export/Sentinel_Rig.glb, both leg JSONs, leg_cycles.ron (all 2026-12-10 06:52), pelvis_v72.py, pelvis_verify.py, LOG.md, HANDOFF_M.md; untracked `_inspection_pelvis/v72/` (4 triptychs), `scripts/__pycache__/`, `docs/agent_runs/2026-12-11_rig_R/`.
- Old chain (`chain4.sh` in the old scratch): bake -> copy blend -> export (took 26,127 s = 7.3 h, machine contended) -> dedupe -> glb check (106 joints, 6 materials, 12 textures, every clip with plate channels) -> JSON write (+ check, result not logged) -> golden -> verify (fin/v72.csv, 07:10) -> parts export (log ends mid-export at 07:11: killed; leg / arm glbs unchanged, v7.1) -> vertex check, renders, rest diff NOT run.
- Worktree blend / glb are md5-identical to the round-4 backup.

### Plan (round 4)
1. A1: prove blend <-> glb (tri counts, bones, skin, verts at 3 poses), JSON check, golden re-extract diff; fix gaps.
2. A2: full v7.2 verification (sweeps 2 deg both legs GAME + CLOSE, 13 cycles), sheets, look, gate table.
3. A3 commit 1; A4 merge infra/integration; A5 cargo tests / clippy / architecture; A6 LODs + dedupe; A7 commit 2.
4. B1 defect table from the A2 sheets and crops; B2 fixes in `pelvis_v73*.py` (k / hinge grid, rows, carves,
   shells, Meshy parts); B3 bake at denser samples (half-frame error <= 0.5 deg) within 200 MB; B4 rebuild + verify.
5. Docs (README v7.2 verification + v7.3, HANDOFF, part viewer motor spin), STATUS.md, final report.

### A1 - was the dead agent's chain complete? (path taken: the chain was complete; nothing re-run)
- Worktree blend / glb md5 = the round-4 backup (aa7412..., 17acfd...). The glb was exported from this blend: export log
  started 23:37, one minute after the blend's save (23:36), and took 26,127 s (machine contended); dedupe ran
  (12 textures, 6 materials).
- Triangle census (`scripts/pelvis_v73_tris.py`, blend vs glb, 197 meshes each): 0 missing, 5 count mismatches, all
  explained: the exporter drops zero-area / loose geometry: stators 4,699 -> 4,695 / 4,696, cuff caps 1,033 -> 1,032
  and 901 -> 900 (91 / 55 zero-area faces), Right_06_Hand 62,282 -> 62,264 (787 zero-area faces, v3 hand, not pelvis).
  New pelvis geometry 79,957 in both. Per-fill budget (<= 6,000): FAIL for `<S>_Hip_Plate_Side_Skin` (9,998 / 10,000),
  unreported in round 3.
- `pelvis_glb_check.py`: one skin of 106 joints (Hip_Motor.L/.R included), JOINTS_0 / WEIGHTS_0 only, <= 4 influences,
  weight sums 1 +- 1.04e-7, all 103 animations carry plate and motor channels, every v7 node on its expected joint.
- `pelvis_glb_verts.py` (36 objects x rest / Loco_Walk f6 / Crouch f9): every object <= 1e-6 m except the stators:
  5.07 mm (L) / 1.90 mm (R) at all three poses = 114 / 108 LOOSE vertices of the decimated stators (no faces; the
  exporter drops them, so the KD check reads their distance). Visible geometry is exact; fixed in v7.3 (step clean).
- `pelvis_json.py --check`: 0 mismatches. Golden: `tests/rig_golden/extract.py` re-run in a scratch mirror ->
  byte-identical to the worktree file and to HEAD (163,422 bytes; git's " M" was line-ending stat only).
- Not finished by the dead agent: leg / arm-only glbs (`export_parts.py` killed mid-export at 07:11: the files are
  still v7.1), the vertex check, the zoom renders and the rest diff. The part glbs are re-exported with v7.3.

### A2 - verifier fixes before measuring v7.2 (so v6 -> v7.3 stay comparable)
- CLOSE see-through baseline: the rest baseline was cast on a 2-px lattice shifted by the pose's screen box, so a
  CLOSE rest pose itself counted 1,768 px "see-through"; the v7.1 / v7.2 CLOSE back numbers (1,760-2,232) were that
  artefact. Now the baselines are cast at every pixel and the lattice is aligned: P_rest = 0 GAME and CLOSE.
- Cycles: the see-through baseline is the frame's own pose with both hips at rest (the Root moves the whole body in
  the Loco clips: 2,400 px of torso / pouch back faces counted before, ~100 after).
- New columns: depth_mm / depth_vis_mm (deepest crossing, all pairs / pairs that showed crossing px), flips; new
  tests M_<L|R|B>:f/a/r (combined poses) and Y_<Action>:<stride>:1 (half frames).
- Bake error (`scripts/pelvis_v73_bakeerr.py`): Blender playback between keys 2.15 deg (Leg_Cycle_Run, Hip_Motor.R;
  plates <= 1.83): the Leg_Cycle_* hip curves are BEZIER and the follower keys LINEAR. What the glb plays (integer-frame
  samples slerped per joint, each hip joint on one axis): 0.137 deg worst (Loco_Sprint, Hip_Plate_Side.L), 0 for every
  Leg_Cycle_* clip. Gate 0.5 deg: PASS in game, FAIL in Blender playback (fixed in v7.3 with denser keys).

### B1 - v7.2 defect table (from the v7.2 ladder: 16 poses x GAME 3 / CLOSE 6 / 6 spots x 3 directions x 2-4-8x =
1,008 renders, `scripts/pelvis_v73_renders.py`; three review subagents + my own look at every cited picture; object
under a pixel by `scripts/pelvis_v73_pick.py`, false-colour renders where the pick was ambiguous)
Ranked by visibility from the GAME camera in walk / run / sprint (hip flex there: 34 / 64 / 71 deg).

| id | poses | camera | what is wrong | objects (measured) | picture (`v73/before/`) |
|---|---|---|---|---|---|
| D1 | flex >= 30 (run, sprint, crouch), f60a20, f90r20 | back / below / back-left; GAME: dark noisy patch under the butt | the thigh top opens behind / below the butt plates: hollow interior, the planar cuff cap (annulus on the C0 cut) tilted up, the faceted hip ball (1,900 tris), and a ring of comb teeth | teeth = `<S>_Hip_Plate_Side_Fill` (false colour), the band's 10 mm border walls whose bottom edge follows the whole-face zigzag (25 turns > 35 deg / 10 cm); cap `<S>_01_Hip_Cap`; ball. GAME see-through up to 110 px (flex), cycles 113-141 | D1_f60_butt_backleft_4x.jpg, D1_f90_butt_backlow_2x.jpg, D1_f60_CLOSE_back.jpg |
| D2 | every pose, rest included | right side, GAME right | flat black panel above the right thigh pouch around the right motor | `Right_01_Hip` / `_02_Thigh` / `Right_Thigh_Strap`: the planar pouch-mount face (normal -X, 11 mm proud of the mirrored left surface; 553 faces) whose UVs all sit on one dark texel (0.585, 0.994); v7 moved the pouch 45 mm down and exposed its top 42 mm | D2_rest_sideR_right_2x.jpg |
| D3 | flex 30-60, f60a20 | front-left, below | background seen through a hole between the crotch plate and the inner thigh top, toothed edges | Pelvis_Centre / `<S>_Hip_Plate_Back_Skin` around the hole | D3_f45_creaseL_frontleft_4x.jpg |
| D4 | flex >= 90 | back | the cuff rim bites a toothed notch into the butt plate | `<S>_01_Hip` vs `<S>_Hip_Plate_Back` | D4_f90_beltback_back_4x.jpg |
| D5 | flex 30-110 | back-left | the side band's thin edge slices across the butt plate | `<S>_Hip_Plate_Side(_Fill)` vs `_Back` (2,913 px over the L sweeps) | D5_f60_sideL_backleft_4x.jpg |
| D6 | rot -30, abd -15, (r30) | front-left | black slot between the thigh-top band and the thigh shell | side band k_rot 0.1 lags the cuff | D6_r-30_creaseL_frontleft_4x.jpg |
| D7 | abd 35 (right) | right | wide slot + comb teeth between hip plate and thigh band | right side band / its walls | D7_a35_sideR_right_2x.jpg |
| D8 | rest, all | 4x-8x back | stair-stepped dark cracks along plate seams (whole-face borders) | plate borders (25-27 turns / 10 cm) | D8_rest_beltback_back_4x.jpg |
| D9 | rest..f110 | 8x side | toothed window bore, sensor disc clips the bezel at f90-110 | stator / bezel | D9_f110_sideL_left_8x.jpg |
| D10 | f90-110 | front-left | torn strips under the motor | side band skin / walls | D10_f110_sideL_frontleft_4x.jpg |
| D-EXP | - | - | stator loose vertices (glb vertex check 5.07 mm) | stators | - |
| D-BUD | - | - | per-fill budget: side skins 9,998 / 10,000 > 6,000 | skins | - |
| D-BAKE | Leg_Cycle_* | Blender playback | follower keys 2.15 deg off between keys (game: 0.137) | plates, motors | - |

Biggest crossing pairs over both v7.2 sweeps (GAME px summed): Pelvis_Belt | `<S>_Hip_Plate_Side` 12,984 / 11,213
(the band's top edge under the belt), Pelvis_Belt | Right side band walls 9,004, back plate | side walls 6,091 / 5,989.

### B2 - courses of action (X7: >= 2 candidates each, expected effect, then measured)
- D1: (a) shrink / deepen the walls and cap (expect: teeth smaller, hollow still there); (b) a ball-joint HOUSING:
  a sphere about the hip pivot, kept only where it is hidden at rest and seen in some pose; every hip part turns about
  that pivot, so the sphere never crosses a part that stays outside its radius (expect: every opened gap shows a smooth
  armour dome; crossing only where parts come inside R); (c) a fixed torso leg cap (tried in v7.1: band crossed it,
  3,050 px - rejected). Built (b) + radial rim walls replacing the planar cap + smoothed wall bottoms and plate borders.
- D2: (a) mirror the left cuff surface onto the right (measured: not symmetric there, the right face is a raised
  platform 11 mm proud; rejected); (b) planar UVs of the face into the cuff's plain armour patch (same material, no new
  maps); (c) a Meshy-made mount plate / retexture over the face. Built (b) first; (c) judged after.
- D3, D6, D7: the housing fills the opened gaps behind them (expected); else a k search for k_rot / k_abd of the band.
- D4, D5: k of the back plate / band at high flex, or <= 4 mm hidden carves on the plates' inner sides.
- D-BAKE: half / quarter-frame keys in the blend (`pelvis_bake.py --step`); the glb samples integer frames anyway.

### B2 - D1 family, approach (b) the ball-joint housing: built, measured, REJECTED
Scripts: `pelvis_v73_lib.py` (hip_housing_exposed, radial_rim_walls), `pelvis_v73.py` steps `rim,housing,tex`.
Built on the v7.2 blend in four variants, GAME sweeps both legs (v7.2 in brackets, same poses):
| variant | what | crossing median flex L (px) | see-through median / max flex L (px) | new pelvis tris |
|---|---|---|---|---|
| v7.3a | R 82 mm sphere 112 x 56, kept where hidden at rest + seen in 22 poses; radial rim walls replace the planar cuff cap | - (pictures only) | - | 99,831 |
| v7.3d | same at 48 x 24 with radial normals, budget culling, stator 3,900 | 299.5 (78) | 146 max (106) | 79,475 |
| v7.3e | + every sphere vertex a moving part passes within 7 mm of (74-pose sweep) dropped | 66 (79.5) | 235 / 421 (78.5 / 97) | 75,674 |
Looked at (v73a 2x / 4x back views, `v73/zoom/housing_*`): the dome does fill the opened gap behind the thigh (no
hollow, no planar cap, no faceted ball) - the picture is better - but:
- a static sphere about the pivot is crossed by every hip part that comes inside its radius, and the cuff shell itself
  spans 72-116 mm from the pivot: the stator, window cups, cuff and rim walls cut through it (v7.3d top pairs:
  stator | housing 9,029 px, rim wall | housing 7,159 / 8,013, cuff | housing 2,205);
- keeping only the sphere no part ever comes within 7 mm of leaves 35 / 48 faces per side (v7.3e): nothing;
- without the planar cap the radial rim walls alone let the camera look into the cuff shell's inside (v7.3e back-face
  hits at flex 60: `Left_01_Hip` 141, `Right_01_Hip` 107 px).
Measured reason it cannot work here: the gap opens exactly where the cuff wall itself sweeps (72-116 mm), so any static
fill there crosses the cuff. Kept from the experiment: nothing of the housing; the cap and the v7.2 rim walls stay.

### B2 - D1b / D8 (comb teeth, ragged borders): border and wall smoothing, measured, REJECTED
False colour (`v73/zoom/D1_teeth_falsecolour_f90.jpg`): the comb ring behind the flexed thigh is
`<S>_Hip_Plate_Side_Fill`, the band's 10 mm border wall, seen edge-on; its top follows the whole-face border zigzag and
its bottom (offset along per-vertex normals) zigzags more. Candidates (X7):
- (a) smooth custom normals on the walls only (expect: the slats shade as one band). Looked at: no visible change.
- (b) `walls`: Laplace-smooth the wall bottom loop (12 iterations; median move 1.3 mm, max 8.7 mm at loop ends), skin
  border carried along, smooth normals (expect: no saw-tooth bottom edge).
- (c) `borders`: the plate borders themselves smoothed along the loop, projected back on the plate, <= 1.5 mm and
  <= 0.45 x the shortest edge (median 0.41-0.46 mm), walls carried (expect: fewer teeth, fewer zigzag crossings under
  the belt).
GAME sweeps (left flex every 5 deg, abd / rot every 10, right flex every 15; v7.2 on the same poses in brackets):
| build | crossing median flex / abd / rot L, flex R | see-through median flex / abd / rot L, flex R |
|---|---|---|
| v7.2 | 79.5 / 50.5 / 119 / 60 | 78.5 / 24.5 / 18 / 73 |
| v7.3f = (b) + (c) | 67.5 / 41.5 / 98 / 58.5 | 88.5 / 38 / 30 / 87 |
| v7.3g = (c) only | 73.5 / 46 / 100 / 65.5 | 87.5 / 38 / 34 / 87.5 |
Crossing falls 8-18 %, but see-through rises 9-16 px median (abd / rot maxima 29-31 -> 51-56, past the 50 gate): moving
a border opens slits against the unchanged neighbour. Both rejected (brief B2: a change must not break another gate).

### B2 - D6 / D7 (slots at rotation / abduction): side band k search (left leg, GAME, rot / abd every 5 deg)
| side k (flex / abd / rot) | rot: crossing med / max, see-through med / max | abd: crossing, see-through |
|---|---|---|
| 0.85 / 0.5 / 0.1 (v7.2) | 119 / 159, 26 / 46 | 48 / 126, 32 / 45 |
| 0.85 / 0.5 / 0.2 | 119 / 167, 25 / 56 | 48 / 126, 32 / 45 |
| 0.85 / 0.5 / 0.3 | 119 / 170, 26 / 54 | 48 / 126, 32 / 45 |
| 0.85 / 0.4 / 0.2 | 119 / 167, 25 / 56 | 59 / 149, 32 / 42 |
| 0.85 / 0.6 / 0.2 | 119 / 167, 25 / 56 | 42 / 127, 33 / 52 |
| 0.85 / 0.7 / 0.3 | 119 / 170, 26 / 54 | 37 / 150, 35 / 57 |
k_rot above 0.1 lifts the see-through maximum past 50; k_abd 0.6-0.7 trades 6-11 px of crossing median for a
see-through maximum over 50. The v7.2 values stay (0.85 / 0.5 / 0.1). The slots of D6 / D7 remain (documented).

### Picture audit before commit 1 (X6)
12 random tiles of `v73/before/` (seed 11) + every D1-D10 crop opened again: D7 right abd 35 slot + black pouch face,
D9 window bore at 8x, CLOSE f90 / f30 back (thigh-top openings below both butt plates), CLOSE f60 left, GAME views at
f60 / f110 / r+-30 / a35 (character small, the hip openings a few dark pixels): all as the table above says.
v7.2 rest diff vs v7.1 (`pelvis_restdiff.py`, 40 views): 0.058 % of character px, max view 0.39 %.

### A4-A6 - merge, Rust, LODs (2026-12-11 evening)
- A4: `git merge infra/integration` (d297f5e) into phase2/rig -> 308215c. One conflict, `.gitignore` (my
  `__pycache__/` line vs the music `_local` lines): both kept. No conflict in `src/`, `Cargo.*` or rig files.
- A5 (CARGO_TARGET_DIR = motion/target, 4 jobs, a headless Blender verifier running alongside):
  `cargo test --locked rig` 44 passed; `animation` 62 passed; full `cargo test --locked` 746 passed, 0 failed,
  1 ignored (the known slide test, not rig); `--features dev` 757 passed, 0 failed, 1 ignored; `cargo clippy --locked
  --all-targets -- -D warnings` clean; `cargo test --test architecture` 57 passed. No failure caused by the rig.
- A6: `cargo test -p mesh_lod` first FAILED (`committed_sentinel_lod_matches_its_source_and_spec`: the LOD file was
  stale vs the v7.2 glb). `mesh_lod dedupe` on the v7.2 glb: 6 -> 6 materials, 12 -> 12 textures (dedupe_glb.py already
  did it; not applied). `cargo run -p mesh_lod --release -- sentinel`: source 2,548,456 tris / 337 primitives; LOD0
  81,548 (3.4 mm), LOD1 28,531 (5.3 mm), LOD2 9,143 (34 mm), LOD3 4,695 (100 mm), Shadow 5,691; 25.0 MB. Matches the
  `player_lod.ron` bands (80 k / 28 k / 9 k / 4.6 k, shadow 5.4 k). Measured errors are above the ron comment's
  2.2 / 4.3 / 30 mm (the switch distances are COORD's, not changed). Then `cargo test -p mesh_lod`: 23 passed, 0 failed.

### B3-B4 - v7.3 build, bake, export (one command chain from the v7.2 blend)
`blender -b <v7.2 blend> --python scripts/pelvis_v73.py -- v73.blend` (default steps `clean,pouchcap`), then
`scripts/pelvis_bake.py v73.blend K.json --step 0.25` (K = side 0.85 / 0.5 / 0.1, back 0.15 / 0.05 / 0.05), then
`export_rig.py` + `dedupe_glb.py`, `pelvis_json.py` (+ `--check`), `tests/rig_golden/extract.py`, `export_parts.py` +
dedupe, `mesh_lod sentinel` (chain: `_scratch/rig_R2/build/chain_v73.sh`).
- clean: stators 3,360 -> 3,246 / 3,500 -> 3,392 vertices (loose ones gone, faces unchanged), cuff caps 1,033 -> 921 /
  901 -> 830 faces (zero-area faces gone). New pelvis geometry 79,817 tris (<= 80,000).
- pouchcap (D2): 553 faces of the right pouch-mount face re-UVed into the cuff's plain armour patch. Measured on the
  pixels that changed (v7.2 vs v7.3 ladder): sideR rest 4x 32,881 px, luminance 0.072 -> 0.156 (armour median
  0.14-0.18), texture std 0.012 -> 0.028; GAME right view 84 px. Looked at (`v73/zoom/D2_*`): the black panel and its
  tab are now painted armour, a flat mount face above the pouch; faint parallel scratch lines on the tab (patch texture).
- Bake (B3): keys every quarter frame in the blend: Blender playback between keys 0.309 deg (was 2.15), the glb
  (integer-frame samples) 0.137 deg (unchanged: the exporter samples integer frames, so the glb animation size is
  unchanged: 170,064,804 bytes before dedupe). Both <= 0.5 deg: PASS.
- glb: one skin 106 joints, 304 nodes, 197 meshes, 103 animations all with plate + motor channels, 156 -> 12 textures,
  54 -> 6 materials, <= 4 influences, weight sums 1 +- 1.04e-7; vertex error vs the blend 1.92e-7 m at rest / Loco_Walk
  / Crouch (the loose stator vertices were the 5 mm of v7.2); triangle census: 197 / 197 meshes, the only count
  differences are the exporter dropping 3-4 collinear triangles per stator and 18 in the v3 right hand.
- JSON: written, `--check` 0 mismatches; golden re-extracted: 163,422 bytes, identical.
- Picture audit before commit 3: 12 random v7.3 ladder tiles (seed 23) + the D2 pair: identical to v7.2 apart from the painted pouch-mount face; D1 openings still show (as logged).

### B4 - v7.3 verification (same harness as v7.2; CSVs `v73/metrics/v73_*.csv`)
- Sweeps, both legs, every 2 deg, GAME + CLOSE: identical to v7.2 within 1-8 px (the geometry is v7.2's but for the
  pouch face UVs and the removed loose / zero-area elements): crossing median flex / abd / rot L 78 / 49 / 110, R 71.5 /
  98 / 84; GAME see-through max L 106 / 36 / 39, R 109 / 73 / 39; CLOSE max L 452 / 144 / 168, R 724 / 284 / 108;
  stretch 0; drum_miss 0 everywhere (stator-frame grid; `v72_drum.csv` shows v7.2 = 0 too).
- Combined poses: both f60 a20 210 px crossing / 147 see-through; both f90 r20 412 / 168; L f60 a20 78 / 71.
- Loco cycles every half frame: Walk 149 / 263, Run 118 / 178, Sprint 129 / 221 (crossing median / max), see-through
  113 / 141 / 123 GAME, drum 0.
- Rest diff v7.2 -> v7.3: 0.097 % of character px over 40 views (max 0.36 %): the pouch face only.
- Videos (`v73/videos/`): Loco_Walk / Run / Sprint and Crouch, GAME (follows the body) + CLOSE, v7.2 and v7.3, the
  sweep at 1/4 speed, `v73_pelvis_demo.mp4` (CLOSE cycles + sweep, GAME run + sweep). Looked at the sweep at flex ~90
  (thigh-top gap visible behind, as D1 says) and the GAME run (character small, hips read clean at that size).
- Pictures: `v73/after/` (same names as `before/`), `v73/sheets/pair_v72_v73_*_2x.jpg` (6 spots x 8 poses, v7.2 |
  v7.3), `v73/zoom/D2_v72_v73_rest4x_a35_2x.jpg`.
- Meshy: none run (LEDGER unchanged; v2 client tested on the balance endpoint: 2,047 credits). The only candidate with a
  quality case, the hip housing, was rejected on geometry; the pouch face uses the armour's own maps (D7 reuse rule).
- Leg_Cycle_* v7.3 (GAME, every frame): identical to v7.2 within 1 px, drum_miss 0 in all 329 frames (v73_cyc_leg.csv).
