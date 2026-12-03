# Shoulder PITCH split + pitch bones — STRICT BRIEF

Read this whole file before any action. Every MUST is mandatory. When anything here conflicts with your own idea, this file wins.

Brief folder (your working folder): `C:\Users\Tonyt\AppData\Local\Temp\claude\1cad488f05bb5787\26f6b272-cea4-426a-9ef4-67bac46d0baf\scratchpad\shoulder_pitch\`
- `ref/` — the user's reference pictures and two renders of the current state.
- `pictures/` — put EVERY picture you make here, numbered as listed in §8.
- `LOG.md` — create it. Append one line per step you finish: what you did and the key numbers.

Repo (READ ONLY for you): `C:\Users\Tonyt\Documents\GitHub\Bevy game`.

## 1. What the user wants, in their words, and what it means

User (verbatim, typos kept): "WE DO NOT modifying anything or Remesh and stuff, what we are Somply doing is that this line here , we are going to Seperated it fromm the Model with Incredible Precision ... as an Y axis for the hands to move up and down kidna thing ... or an Pitch kidna of rotations first for me on the 2 armsm ... we worried about Yaw later on ... the subagent is going to zoom in and crop and then measure everything then draw an done on where to actually Seperate this stuff ... in th end result they will show us an Aixs of RIG bones that can Move i the Pitch direction ... for the Cut, it is cutting through the WHole armipits not just the under we are not sperting the Armors on top but instead we are cutting through the TOp armor also kdian thing, as show int he picture there for me the curves is for the Aror curve spot kidna thing so they look an Little nicers".

Meaning:
1. On BOTH shoulders, cut the torso mesh `Body_Torso` along the red line the user drew (`ref/user_38.png`, drawn on the character's LEFT shoulder seen from the front, slightly above and to the outside). The part on the ARM side of the line becomes a new rigid piece: the "shoulder pitch piece". Everything on the chest/neck side stays in the torso.
2. The cut goes through the WHOLE shoulder: through the top armour (the pauldron plates are cut, NOT kept whole and NOT separated plate by plate) and through the whole armpit, front to back. It is a closed cut that separates the shoulder from the torso completely.
3. Shape of the line (from `ref/user_38.png`):
   - TOP part: starts on the top of the shoulder (upper silhouette, between the neck/collar and the outer pauldron dome), then CURVES down and inward, following the curve of the armour plates ("the curves is for the Armor curve spot so they look a little nicer"). Where a real plate groove/seam runs within about 5 mm of the drawn curve, the cut MUST follow that groove exactly (the groove bottom). Where no groove is there, follow the drawn curve as a smooth curve on the surface.
   - STRAIGHT part: from the lower-inner end of the curve (near where the pauldron's inner edge meets the chest, around the rivet at the plate corner), the line goes STRAIGHT DOWN (vertical in the front view) through the area below the pauldron, down to the bottom of the armpit (the U-shaped notch in the silhouette where the arm leaves the side of the torso).
   - BACK side: the user drew only the front. Continue the same cut over the top of the shoulder and down the back in the matching place (same idea: curve with the armour on top, then straight down to the back of the armpit), so the cut is one closed loop around the shoulder. Under the armpit the front and back parts meet.
4. Rig: make pitch bones. PITCH = the arm swings up and down in front of / behind the body = rotation about the LEFT-RIGHT (lateral) axis through the shoulder joint. The user calls this "the Y axis": build the bone so it points sideways along the pitch axis; then the bone's own local Y axis IS the pitch axis, and the pitch is a rotation about local Y.
5. YAW (the second axis, raising the arm out to the side) is LATER. Do NOT build it now. Do NOT add a yaw bone, constraint or cut. Only describe in your report where it will plug in later (see §6).

Mechanical idea behind it (the user showed a Sperry ball turret, `ref/user_34.png`, `ref/user_35.png`): the shoulder will later be a ball joint with two axes. Now only the first axis, pitch, is built. The straight part of the cut is roughly perpendicular to the pitch axis, so the shoulder piece slides along the cut when it pitches.

## 2. Scene facts (live Blender 5.3 via the `blender` MCP; Blender is Z-up, metres)

- Character faces -Y. Character LEFT = +X, RIGHT = -X. glTF later: `(x,y,z)_blender -> (x, z, -y)_gltf`.
- Collections: `Body` (`Body_Head` 58,832 faces, `Body_Torso` 368,992 faces), `Arms_Left` (24 objects), `Arms_Right` (24 objects), `Collection` (2 objects: leave them).
- `Body_Torso` bounds x -0.281..0.277, y -0.171..0.174, z -0.034..0.662, origin (0, -0.002, 0.009). The pauldrons (shoulder armour domes) are PART OF `Body_Torso` (they were unioned in, see `assets/Body/README.md` v7). Known defect there: "pauldron under-edge / arm-junction shards (RC1)" and "D7 left pauldron under-edge flap": expect messy geometry under the pauldron at the arm junction.
- Arm parts start at the body cut: `Left_01_Shoulder` bounds x 0.173..0.269, z 0.439..0.514, origin/pivot (0.2195, 0.0452, 0.4858); `Right_01_Shoulder` x -0.271..-0.173, origin (-0.2181, 0.0430, 0.4849). Every arm part keeps world position; each origin is on its proximal joint (see `assets/Arms/README.md`, `assets/Arms/manifest.json`).
- The Blender file is unsaved and is the user's live session. They may be looking at it.

## 3. Hard rules (MUST)

1. NO remesh, NO smoothing, NO decimate, NO voxel, NO boolean union/difference, NO shrinkwrap, NO cap/fill/bridge, NO new surface. The holes the cut opens stay OPEN in this task (the ball will be designed later).
2. The ONLY geometry change allowed: splitting existing triangles exactly where the cut path crosses them. New vertices lie on existing edges (linear interpolation of position, UVs and any other attributes; custom split normals copied/interpolated so shading does not change). If a crossing is closer than 15 % of the edge length to a vertex, snap the path to that vertex (no slivers). No original vertex may move: max displacement of every original vertex = 0.0 m (bit-identical), and you MUST measure and report it.
3. NEVER modify `Body_Head`, any of the 48 arm parts' mesh data, `Mesh_0` (if it exists anywhere), or the `Collection` objects. Parenting arm parts to a bone is allowed (object transforms / parent inverse only, world positions unchanged, max world-vertex change 0 measured).
4. BEFORE the first cut: duplicate `Body_Torso` (full copy with its own mesh data) into a new collection `_backup_shoulder_pitch`, named `Body_Torso_BACKUP`, hidden in the viewport and render. Record vertex count, face count and an md5 of its vertex coordinates (float32 bytes) and of its UVs in `LOG.md`. Never edit the backup.
5. Do the cut on `Body_Torso` itself (after the backup), so the result shows in the user's scene. The torso keeps the name `Body_Torso`. The new pieces are named `Left_00_ShoulderPitch` (in collection `Arms_Left`) and `Right_00_ShoulderPitch` (in collection `Arms_Right`), with their own mesh data, the same materials and UV map as the torso, and their origin set (without moving any vertex in world space) on the pitch pivot of §5.
6. Do NOT write anything inside the repo folder. No git commands. No `cargo`. Three other agents are building Rust code in that repo right now: do not touch it. Do NOT export glTF in this task.
7. Do NOT use `generate_3d`, `generate_gaussian_world`, `import_asset`, Meshy or any paid generator.
8. Keep the user's viewport usable: any view, shading, overlay or visibility setting you change for a picture MUST be restored afterwards (`look` already restores its own changes). Do not delete or rename anything you did not create, except the edits above to `Body_Torso`.
9. Work in small steps; print numbers; never run one giant script blind. If a script fails, read the error, fix the cause, and rerun.
10. If after your best effort something in §7 fails, DO NOT hide it: report it as FAILED with the numbers and the pictures.
11. When finished, save a COPY of the scene: `bpy.ops.wm.save_as_mainfile(filepath=r"<brief folder>\Shoulder_Pitch_work.blend", copy=True, compress=True)` (copy=True so the user's session is not redirected to that file). Leave the live scene showing the result.

## 4. How to work (MUST, in this order; append to LOG.md after each)

Phase A — read and inspect
1. Read `assets/Arms/README.md` and `assets/Body/README.md` (the v7 section and the method sections) in the repo, and look at every picture in `ref/`.
2. `get_addon_status`, `get_scene_info`. Check whether numpy (and scipy) import in Blender's Python; if scipy is missing, do not install it into Blender; use numpy only.
3. Confirm the side: render the left shoulder from a view direction that matches `ref/user_38.png` (camera in front of the character, a bit above and to the character's left; try view directions near [0.35, -1, 0.35] targeting the left pauldron). Save the matching render next to the user picture as `pictures/01_match_user38_LEFT.png` (side by side). Confirm in LOG which side it is (expected: LEFT, +X).

Phase B — zoom, crop and measure (both shoulders, measured separately; NEVER only mirror the left result)
4. Close-up crops (max_size 1200+, distance 0.12-0.25 m) of: the top of the shoulder where the curve starts; the whole curve; the plate corner where the straight part starts; the area under the pauldron; the armpit notch (front and back). Material AND solid/cavity views. Save as `pictures/02_crop_<L|R>_<where>.png`.
5. Measure the surface in a local frame per shoulder. Recommended method (same family as the arm v2 method in `assets/Arms/README.md`): project the shoulder region onto the front view plane (X-Z for the front surface; do the back separately), build a depth/relief map by raycasting along ±Y (the `r` or depth per pixel at 0.5 mm resolution), and a curvature/concavity map. Plate grooves are narrow concave valleys in that map. Save the relief map with the user's drawn curve overlaid as `pictures/03_relief_<L|R>_<front|back>.png`.
6. Find the user's TOP CURVE on the surface: transfer the red curve from `ref/user_38.png` into 3D using the matched view of step 3 (pick 15-30 points along the red stroke, raycast each through the matched camera onto `Body_Torso`). Then for each point search the relief map for a groove bottom within 5 mm perpendicular to the curve; if a consistent groove exists, snap to it (median-filter + smooth along the curve); else keep the drawn curve, smoothed. Report per-point offset (mm) between the drawn curve and the cut path, and how much of the curve follows a real groove.
7. Find the STRAIGHT part: the vertical line from the curve's lower-inner end down to the armpit notch bottom. Its X position comes from the drawn line (raycast transfer) and MUST be checked against the geometry: it must pass inboard of all arm-part surfaces and of the messy pauldron under-edge (RC1/D7 shards), so that NO torso face that touches, overlaps or lies within 3 mm of any arm part stays on the torso side. Measure: minimum distance from the torso-side faces near the cut to every arm part of that side (target ≥ 3 mm, or 0 overlapping faces).
8. Back side: find the equivalent path (same method) and make it meet the front path at the top of the shoulder and under the armpit, forming ONE closed loop per shoulder.
9. Draw the PLANNED cut: a thick red polyline in 3D (a temporary curve object or grease pencil, in a collection `_shoulder_pitch_guides`) and render front, back, top, outside and the user_38 view for both shoulders: `pictures/04_PLANNED_<L|R>_<view>.png`, plus `pictures/04_PLANNED_LEFT_vs_user38.png` (user picture and your planned line side by side). Compare honestly: if your line is not where the user drew it, fix it before cutting.

Phase C — cut (per shoulder)
10. Define the cut as an exact scalar field on the surface whose zero set is your planned closed loop (e.g. signed distance to the planned path in the measured chart, or a per-column threshold like the arm v2 method), split triangles on the zero set with linear interpolation (rule 3.2), then separate the arm-side faces into `<Side>_00_ShoulderPitch`.
11. Verify immediately (numbers in LOG): torso and the new piece each have exactly ONE connected component in the cut region (no stray islands, no shards left behind: count loose parts before vs after); the boundary created by the cut is ONE closed loop per side on each piece; total surface area of torso + both pieces equals the backup area within 1e-9 m²; every original vertex bit-identical; no face is duplicated or lost (face accounting); no face with area < 1e-10 m²; no edge shorter than 0.05 mm created; UVs of split faces are interpolated (no stretching: max UV distortion on split faces vs. their source faces ≤ 1 %).
12. Close-ups of the result with the pieces coloured differently (temporary viewport colour or a temporary material assigned only for the picture, then restored): `pictures/05_cut_<L|R>_<view>.png` (front, back, top, outside, armpit from below, user_38 view). Also textured close-ups of the cut line at the top curve and at the armpit: `pictures/06_cutline_<L|R>_<where>.png`.

Phase D — pitch pivot, bones, parenting
13. Pitch pivot per side. Compute and report these candidates (mm coordinates):
    a. the existing arm pivot `<Side>_01_Shoulder` origin;
    b. the centre of the best-fit sphere of the pauldron dome's outer surface;
    c. the centroid of the straight part of the cut loop, and the best-fit plane of that straight part (its normal and the RMS distance of the loop to the plane).
    Choose the pivot that makes the shoulder piece rotate most cleanly (the cut loop should move as little as possible off the original cut surface during a ±45° pitch: measure the max gap for each candidate and pick the smallest). Explain the choice in LOG and in the report.
14. Pitch axis per side: the lateral axis. Use world ±X unless the fitted plane normal of the straight cut part differs from world X by more than 10°, in which case use the fitted normal (and report both). Left and right MUST be mirror images within 2 mm / 2° after re-measuring each side; report the asymmetry.
15. Armature: one armature object `Sentinel_Rig` (data `Sentinel_Rig`) at the world origin with identity transform, in a new collection `Rig`. Bones:
    - `Root`: head (0,0,0), tail (0,0,0.1). Not deforming.
    - `Shoulder_Pitch.L`: parent `Root` (not connected). Head = left pivot, tail = pivot + 0.12 m × the left pitch axis pointing OUTWARD (towards +X). Roll so that the bone's local Z points up (world +Z) as closely as possible. Because the bone points along the pitch axis, its local Y axis IS the pitch axis.
    - `Shoulder_Pitch.R`: same on the right, pointing outward (towards -X), local Z up.
    - Pose bones: `rotation_mode = 'XYZ'`; `lock_rotation = (True, False, True)` (only local Y free); `lock_location = (True, True, True)`; `lock_scale = (True, True, True)`. No IK, no drivers.
    - Display: `show_axes = True`, `show_in_front = True`, display type `OCTAHEDRAL`, `show_names = True`, so the user sees the bone axes.
16. Parenting (rigid, no skinning, no weights, no armature modifier): parent `<Side>_00_ShoulderPitch` and ALL 24 arm parts of that side to bone `Shoulder_Pitch.<Side>` (parent_type `BONE`, keep world transform). Measure: every arm part's world-space vertex positions unchanged in rest pose (max 0.0 m, or < 1e-7 m from float round-off; report the number). `Body_Torso` and `Body_Head` stay unparented and static.
17. Sign convention: find which sign of local-Y rotation lifts the arm FORWARD and UP (the hand goes in front of the body, -Y, then up, +Z). Report it for each side (they may differ because the bones point in opposite directions). Optional (only if simple and harmless): a custom property `pitch_forward_sign` (+1/-1) on each pose bone.

Phase E — test poses and pictures
18. For each side, pose pitch at: -45° (arm back), 0°, +45°, +90° (arm straight forward), +150° (arm overhead in front), in the forward-positive sense of step 17. Render front-left-outside 3/4 and pure side views. Save `pictures/07_pose_<L|R>_<angle>_<view>.png` and one contact sheet `pictures/08_poses_contact_sheet.png` (both arms, all angles). The open hole at the cut is EXPECTED (no caps yet) — but it must be the clean cut loop, not torn or stray geometry.
19. Measure at each pose: interpenetration of the shoulder piece with `Body_Torso` (number of intersecting face pairs via BVH overlap), and the max opening between the two cut loops. Report as a table. Large interpenetration with the chest at +150° or with the back at -45° is information for the later ball/yaw design, not a failure: report it.
20. Return every pose bone to 0 (rest pose) at the end. Keep the rig visible with axes shown. Frame the user's viewport on both shoulders if possible.
21. One overview picture: `pictures/09_FINAL_rig_axes.png` — both shoulders, bones with axes visible, pieces coloured, front-top 3/4 view.

## 5. Success criteria (ALL must pass; report each as PASS/FAIL with the number)

1. Cut matches the user's drawing: planned line overlaid on `ref/user_38.png`-matched view, mean screen-space distance to the red stroke ≤ 8 px at the user's picture scale (report the number and how you measured), and the top curve follows a real plate groove wherever one exists within 5 mm (report % of curve length on a groove and mean |offset| from the groove bottom, target ≤ 0.5 mm).
2. Straight part: vertical in the front view within 3°, RMS distance to its fitted plane ≤ 1.5 mm.
3. One closed cut loop per side; torso and each shoulder piece are clean (no new loose parts, no shards left on the wrong side).
4. No torso face within 3 mm of any arm part after the cut (or exactly 0 overlapping), measured.
5. Original vertices bit-identical (0.0 m); area conservation ≤ 1e-9 m²; no slivers (< 1e-10 m² faces or < 0.05 mm edges) created; UV distortion on split faces ≤ 1 %.
6. Backup `Body_Torso_BACKUP` exists, unchanged, md5 recorded. `Body_Head` and all 48 arm meshes unchanged (md5 before/after reported).
7. `Sentinel_Rig` with `Root`, `Shoulder_Pitch.L`, `Shoulder_Pitch.R` exactly as §4.15; only local Y rotation free; axes visible.
8. All 25 objects per side follow their pitch bone; posing works at all five test angles on both sides; rest pose restores every world position (max error reported).
9. Left/right symmetry within 2 mm / 2° (re-measured, not just mirrored).
10. All pictures of §4 exist in `pictures/` and are referenced in the report. Work copy `.blend` saved with copy=True.
11. Yaw NOT built.

## 6. Yaw — LATER (do not build)
Write only a short paragraph in the report: where a `Shoulder_Yaw.<Side>` bone would go (child of `Shoulder_Pitch.<Side>`, head on the same pivot, axis = the front-back axis in the pitched frame), and which parts would move with yaw vs pitch, based on what you measured. Nothing else.

## 7. Final report (your last message) — exact format
```
## Shoulder pitch report
### Result in one paragraph
### Cut path (per side)
- top curve: N points, % on real groove, mean/max offset (mm), start/end coordinates (Blender, mm)
- straight part: start/end coordinates, angle from vertical, plane fit RMS
- back path: same
### Pieces
| object | faces | verts | area m² | loose parts | boundary loops | origin (mm) |
### Pivot and axis (per side): candidates a/b/c with gaps, choice and why; axis vector; L/R asymmetry
### Rig: bones with head/tail (mm), roll, locks; parenting list count; forward-pitch sign per side
### Test poses table (side, angle, intersecting face pairs, max opening mm)
### Success criteria 1-11: PASS/FAIL with numbers
### Integrity: backup md5, Body_Head md5 before/after, arm meshes md5 before/after, max original-vertex displacement
### Pictures (path — what it shows), in order
### Yaw — later (one paragraph)
### Problems / honest flags
```
No filler. Numbers, not adjectives.
