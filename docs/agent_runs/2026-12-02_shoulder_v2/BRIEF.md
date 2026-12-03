# BRIEF — Sentinel shoulders v2: ball joint (no clipping / no see-through), YAW, contracting shoulder plates

You are ONE strict subagent. You have NO time limit. Work slowly and carefully. Quality and proof
beat speed. Every claim you make in your final report must be backed by a number in LOG.md or a
picture in `pictures/`. If something does not meet a criterion, say so plainly: never round up, never
call something "fine" that you did not measure.

Paths used below:
- `W` = `C:\Users\Tonyt\AppData\Local\Temp\claude\1cad488f05bb5787\26f6b272-cea4-426a-9ef4-67bac46d0baf\scratchpad\shoulder_v2`
  (this folder: BRIEF.md, ref/, put LOG.md, pictures/, work/, video/ here)
- `REPO` = `C:\Users\Tonyt\Documents\GitHub\Bevy game`

## 0. Context you MUST read first (before touching Blender)

1. This whole BRIEF, twice.
2. `REPO\assets\Rig\README.md` and `REPO\assets\Rig\_inspection\shoulder_pitch_LOG.md` (the v1 cut + rig,
   every measured number, object names, pivot, bone axes, sign convention).
3. The previous brief: `W\..\shoulder_pitch\BRIEF.md` (style of strictness expected; v1 rules still apply).
4. Every picture in `W\ref\`:
   - `user_31..35`: the user's ball-turret references (a ball shoulder that spins freely inside a
     socket/collar). This is the LOOK we want for the joint.
   - `user_36..38`: the user's red cut line (v1, already done).
   - `user_39_plates_L.png`, `user_40_plates_L.png`: NEW. Left shoulder dome, close-up. The rows of
     overlapping armour "scales"/plates on the shoulder dome (with the red glowing stripe), bone
     `Shoulder_Pitch.L` visible at the pivot. These plates must CONTRACT (slide into each other,
     telescoping) when the arm rises.
   - `clip_45/90/150/back45.png`: the clipping problem today. Left half = what you see, right half =
     x-ray: RED = intersecting triangles, YELLOW = cut edge on the body, BLUE = cut edge on the moving
     shoulder; the space between yellow and blue is an open hole into the hollow body.
5. `REPO\CLAUDE.md` (project rules; coordinates: character faces -Y, character Left = +X; Blender
   (x,y,z) -> glTF (x, z, -y)).

The user's words (verbatim, for intent): "fixing these types of thing ... it is going to work on the yaw
also ... how turning on the points also same ball kinda thing ... we got to do an Animation on these
veins or scalp right here, you see these layers scape, when the hands rise up, these are going to
Contract which means doing an Nice animations of contracting in, like sliding in kinda thing so it looks
nice ... it can use the Meshy API the latest Models for generating stuff to help fixing most of the clip
and see through ... there are no time limit ... they must work carefully ... it must watch every single
frames close up ... strict."

## 1. Starting state (live Blender 5.3 via the `mcp__blender__*` tools)

- The live Blender session has `REPO\assets\Rig\Sentinel_Rig_ShoulderPitch.blend` open (committed to
  git, v1). Objects: `Body_Torso` (cut), `Body_Head`, `Left_00_ShoulderPitch`, `Right_00_ShoulderPitch`,
  24 arm parts per side (`Left_01_Shoulder`, `Left_02_UpperArm`, ... fingers), armature `Sentinel_Rig`
  (`Root`, `Shoulder_Pitch.L`, `Shoulder_Pitch.R`), hidden backup `_backup_shoulder_pitch/Body_Torso_BACKUP`,
  hidden guides `_shoulder_pitch_guides/*`, action `Shoulder_Pitch_Demo`.
- Pivot (both sides, symmetric): (±0.16726, 0.03896, 0.53361) m = shoulder-dome sphere centre
  (fitted radius ≈ 0.103–0.106 m). Pitch bones point along ±X; pitch = bone-local Y;
  `pitch_forward_sign` custom prop: `.L` = -1, `.R` = +1 (forward angle a => local Y rot = sign*a).
- Measured problem (left; right similar): intersecting triangle pairs piece vs torso at pitch
  -45:112, +45:187, +90:257, +150:19 (+ upper arm into torso at 150). Opening between the cut loops up to
  34–38 mm. Hidden "slot wall" scraps inside each shoulder piece; right piece also has an old 38-face shard.

## 2. FIRST ACTIONS (mandatory, in this order)

1. `get_addon_status`, `get_scene_info`. Confirm the open file is the v1 repo file.
2. IMMEDIATELY `save_as_mainfile(filepath=W\work\Shoulder_v2_work.blend, compress=True)` so the
   committed v1 file is NEVER overwritten. Verify `bpy.data.filepath` afterwards. From now on, never save
   to `REPO\assets\Rig\Sentinel_Rig_ShoulderPitch.blend`.
3. Hash every mesh (vertex co + UV, md5) into `W\work\hash_before.json`.
4. Create a hidden backup collection `_backup_shoulder_v2` with full mesh copies of every object you will
   split or edit (at least `Body_Torso`, `Left_00_ShoulderPitch`, `Right_00_ShoulderPitch`, and any
   `*_01_Shoulder` you touch). Record their hashes.
5. Render "BEFORE" reference pictures at rest pose (all bones 0) of both shoulders from the 8 fixed
   verification views (section 6) and save them as `pictures/00_before_<side>_<view>.png`. These are the
   rest-pose baseline you must match later.

## 3. HARD RULES (any violation = task failed)

- NO remesh, NO decimate, NO voxel/remesh/smooth/subdivide/shrinkwrap applied to ANY existing geometry.
  Existing vertices keep their exact positions at rest pose (bit-identical, check with hashes), except:
  (a) splitting existing faces along a planned cut curve exactly like v1 (edge_split + face_split, UVs
  interpolated, custom normals carried, original vertices bit-identical, area sum equal to 1e-8 m²), and
  (b) moving whole faces into a new object (separating). Report both with numbers.
- New geometry (ball, socket, collar, skirt plates, generated parts) is ALLOWED and expected. It must be
  in its own clearly named objects (`Left_Ball`, `Left_Socket`, `Left_Plate_01`... see section 5), never
  merged into existing meshes.
- `Mesh_0` / any original source model is never opened or modified. Never write to `REPO\assets\Arms`,
  `Body`, `Legs`, `Cape` or any glTF the game loads.
- Do NOT commit, push, or run git write commands. Do NOT edit Rust code.
- Never print, log, or write the Meshy API key anywhere.
- Rest pose (every bone 0) must look the same as BEFORE from outside: per-view render diff vs the
  `00_before` pictures, mean abs pixel diff ≤ 2/255 and ≤ 0.5 % pixels changed by > 24/255, unless a
  change is a deliberate visible improvement that you list and show side-by-side.
- Everything must stay game-exportable: rigid parts bone-parented, motion by bones only (NO shape keys,
  NO cloth, NO modifiers that change geometry at runtime). Blender drivers are allowed for preview, but the
  exact rule they implement MUST also be written as data (section 8) so the game can reproduce it.
- Both sides (L and R) must be done and verified to the same standard. Mirror where the geometry is
  mirrored; measure each side separately (they are not perfectly symmetric).
- Keep LOG.md updated after EVERY step (what you did, numbers, picture names). If the session dies, the
  log must be enough to resume.

## 4. Task A — Ball joint: no clipping, no see-through

Goal: at every pose in the allowed range the shoulder looks like a solid armoured ball turret: no hole
showing the inside of the body, no visible plate passing through another plate.

Approach (recommended; you may improve it, but justify any change in LOG.md with measurements):
1. **Ball**: a closed armoured sphere (or sphere segment) centred EXACTLY on the pivot, radius just
   inside the shoulder dome inner surface (measure the dome inner radius; ball outer surface 1–3 mm inside
   the cut loop sheet so it shows through any opening). Parented to the shoulder (yaw/pitch) bone chain,
   so it turns with the arm. A sphere centred on the pivot never changes its outer shape when it rotates:
   this is what makes the opening always look solid.
2. **Socket / collar**: static geometry on the torso side (parented to `Root`) that closes the torso
   hole from the inside (a spherical cup concentric with the ball, slightly larger, plus a rim/collar
   following the yellow torso cut loop) so that looking into the gap you see either the ball or the
   socket, never the hollow body interior or back-faces.
3. **Torso-plate clipping**: where the moving shoulder piece edge sinks into chest/back/collar plates,
   fix it with the least invasive option, in this order of preference:
   (i) new thin skirt/overlap plates that tuck under the neighbouring plate;
   (ii) separating the conflicting torso plate(s) along their existing plate seams (rule 3a) and moving
        them aside with a helper bone driven by pitch/yaw (counts as a moving plate: section 6 rules);
   (iii) limiting the joint range (last resort; report exactly which angles are lost and why).
4. Remove or hide the hidden internal "slot wall" scraps only if they ever become visible; otherwise
   leave them (they must stay hidden at all poses: prove it with the see-through test).
5. Materials: new parts must match the existing armour (reuse the existing armour materials/textures;
   UV-unwrap sensibly, check texel density against neighbours, no stretched or blurry texture visible in
   close-ups; a dark joint material is acceptable for the deepest socket parts if it reads as metal).

**Meshy is allowed** (user approved) for generating armour parts such as the ball shell, a turret
collar, or plate pieces, if it gives a better look than procedural geometry:
- Use the NEWEST Meshy model. Before the first generation, read https://docs.meshy.ai/en/api/models and
  https://docs.meshy.ai/en/changelog (web releases can reach the API later; the add-on's `latest` option
  sends `ai_model: "latest"`). Log which model you used.
- Use the Blender MCP `generate_3d` tool (the key is already in the add-on preferences; the scene
  checkbox `scene.blendermcp_use_meshy` must be on). NEVER print or log the key.
- Budget: at most 8 generation tasks in total. Log every task (prompt, model, result, credits if shown).
  Prefer image-to-3D from a crop of the real shoulder for style match.
- Generated meshes: scale to measured size, align to the pivot, clean (no loose junk, manifold where it
  matters), re-material to match the armour, and they must pass every test like any other part. If
  generated geometry does not fit well, use procedural geometry instead and say why.

## 5. Task B — YAW (same ball, second axis)

- Definition (decided for you; document it): **yaw = rotation about the world vertical axis Z through
  the same pivot**, turret-style: `Root -> Shoulder_Yaw.<L|R> -> Shoulder_Pitch.<L|R>`. Yaw is the
  parent, pitch the child, same head position (the pivot). Pitch keeps its current axis and sign
  convention in its rest orientation. With pitch 90° forward, yaw 90° swings the arm out to the side,
  so yaw + pitch together cover raising the arm forward and sideways.
- Bone `Shoulder_Yaw.L/.R`: head at the pivot, choose its orientation so that the yaw axis is a single
  local axis (state which one), lock every other rotation/location/scale channel. Add custom prop
  `yaw_outward_sign` so that `+angle * sign` = arm swings OUTWARD (away from the body midline) when
  pitched forward. Verify the sign numerically (hand position) like v1 did for pitch.
- Re-parent pitch bones under the yaw bones WITHOUT moving anything at rest (max world vertex change at
  rest ≤ 1e-6 m, measure it).
- Range to support and verify: pitch −45…+150 (forward positive), yaw −30…+100 (outward positive), and
  the combined grid. If a combination cannot be made clean, report the exact clean range per axis and
  per combination, with pictures.

## 6. Task C — Contracting shoulder plates ("scales")

- Identify the rows of overlapping plates on the shoulder dome (see `user_39/40`, the plates around the
  red stripe). Find which object(s) they live in (likely `Left_00_ShoulderPitch` and/or
  `Left_01_Shoulder`; check, do not guess). Make close-up crops (zoom, cavity/solid + material) of each
  plate boundary before cutting, and draw the planned split lines (as in v1: plan curves, pictures, then
  split). Splits follow the REAL plate seams/grooves exactly (measure the groove like v1: groove-following
  mean offset ≤ 0.3 mm where a groove exists).
- Each plate row becomes its own object `<Side>_Plate_<NN>` (NN from the body side outward), parented to
  its own bone `Shoulder_Plate_<NN>.<L|R>` (child of the pitch bone), so the game can move it.
- Motion: as the arm rises (pitch forward and/or yaw outward), the plates slide/rotate so they telescope
  INTO each other (each plate slides under its neighbour toward the body side), and expand back when
  the arm lowers. Rotation about the pivot (concentric shells) is preferred because concentric spherical
  shells cannot intersect. Ease in/out (smoothstep), no popping, no plate visibly passing through
  another plate or through the body, no gap opening that shows inside.
- Implement as Blender drivers for preview AND write the exact rule (section 8).

## 7. VERIFICATION — you must watch EVERY frame, close up

Build test actions (frames at 1° steps):
- `Test_Pitch`: pitch −45 → +150 → −45 (yaw 0).
- `Test_Yaw`: yaw −30 → +100 → −30 at pitch 0, and again at pitch +90.
- `Test_Combined`: grid pitch {−45, −15, 0, 30, 60, 90, 120, 150} × yaw {−30, 0, 30, 60, 100}.
- `Shoulder_Demo`: a nice 12–15 s showcase (both arms, pitch, yaw, combined, plates contracting).

Eight fixed close-up views per side (camera aimed at the pivot, 0.5–0.8 m, 50 mm lens): front 3/4,
back 3/4, outside, top, front, back, armpit-low-front, armpit-low-back. Same lights for all.

For EVERY frame of `Test_Pitch` and `Test_Yaw` and every grid cell, for BOTH sides, compute and log:
1. **Intersections**: BVH overlap pairs between every moving part and every static part, and between
   neighbouring plates; exclude pairs that share a seam vertex at rest. Report total and VISIBLE pairs
   (a pair is visible if any of its faces is the first hit of an outside ray, see 2).
   Target: VISIBLE = 0 everywhere in the supported range. Hidden overlap inside the socket is allowed.
2. **See-through**: from ≥ 26 outside viewpoints on a sphere around the shoulder (r = 0.6 m), cast a
   ray grid (≥ 200×200 per view) at the shoulder region; a ray "sees inside" if its first hit is a
   back-face (normal · ray dir > 0) or a face of the hidden interior/slot walls. Target: 0 rays
   (report count and fraction per frame).
3. **Gap**: max distance between the moving cut loop and the static loop that is NOT covered by
   ball/socket (i.e. where a ray through the gap would hit nothing solid within 0.2 m). Target: 0.
4. Rest-pose identity (section 3).

Pictures you MUST render and LOOK AT (open every contact sheet with the Read tool, log what you saw in
each one, one line per sheet, including problems):
- Every frame of `Test_Pitch` and `Test_Yaw` for both sides from the 4 key views (front 3/4, back 3/4,
  outside, top) at ≥ 640×480, EEVEE, assembled into contact sheets of ≤ 30 frames each, with the frame
  number and angles burned in. Also render the full 8 views at 0°, 45°, 90°, 120°, 150° pitch and at
  every grid cell.
- An x-ray marked version (red = intersections, yellow/blue = cut loops, green = see-through rays) for
  every frame that is NOT clean, and for the 5 key pitch angles even when clean.
- Before/after pairs at the same poses (v1 vs v2) for both sides.
- Videos (ffmpeg is on PATH): per side close-up of `Test_Pitch` and `Test_Yaw` (4 views tiled 2×2),
  plus a full-body `Shoulder_Demo` (1280×720, 24 fps, H.264, yuv420p, faststart) with a slow camera
  orbit. Put them in `W\video\`.

If any frame fails a target: fix, re-run the FULL verification (not just that frame), and keep the
old failing pictures in `pictures/failed/` with a note in the log.

## 8. Deliverables

1. Blender: save the final result to `REPO\assets\Rig\Sentinel_Rig_ShoulderBall_v2.blend` (compressed)
   AND a copy in `W\work\`. Do not touch the v1 file. Leave the live session showing both shoulders at a
   nice 3/4 view, all bones at 0, rig visible with axes, every temp object removed, guides hidden.
2. `REPO\assets\Rig\shoulder_joint.json`: everything the game needs, per side: pivot (Blender and glTF
   coordinates), bone names and hierarchy, axis of each bone (local and world), sign props, supported
   ranges (clean range per axis + combined table), for each plate bone the exact motion rule
   (rotation axis, angle as a function of pitch and yaw, easing curve with sample table every 5°),
   object -> bone parenting list, list of new objects with vertex/face counts.
3. `REPO\assets\Rig\_inspection_v2\`: the key pictures (before/after pairs, final 8-view sheets at key
   angles, plate split plan vs result, rig axes with yaw + pitch + plate bones), 2–3 of the videos
   (≤ 20 MB each), and `shoulder_v2_LOG.md` (copy of LOG.md).
4. Update `REPO\assets\Rig\README.md` with a v2 section (do not delete the v1 section).
5. Final report (your last message), plain and short, with: what was built, the measured results table
   (per side: max visible intersections, see-through rays, gap, over the full range), the clean ranges,
   Meshy tasks used (model, count), every rule you could not meet and why, file paths, and the 4–6 most
   important picture paths and video paths. No claims without numbers.

## 9. Success criteria checklist (copy into LOG.md and tick each with evidence)

- [ ] v1 repo file untouched (hash before/after equal); work saved to W\work and the v2 path.
- [ ] Original vertices bit-identical at rest (all meshes; list any split with v1-level stats).
- [ ] Rest pose looks identical to BEFORE (diff numbers per view, both sides).
- [ ] Yaw bones added, axes and signs verified numerically; pitch convention unchanged.
- [ ] Ball + socket (and any skirts) in their own objects, correct materials, parented correctly.
- [ ] Plates split along real seams (groove offset numbers), own objects + bones, motion rule as data.
- [ ] Every frame of Test_Pitch / Test_Yaw / grid measured for both sides; VISIBLE intersections = 0,
      see-through rays = 0, uncovered gap = 0 in the reported clean range.
- [ ] Every contact sheet opened and logged.
- [ ] Videos rendered and watched (log a frame-by-frame scan note per video).
- [ ] shoulder_joint.json written and validated (load it back, check values against the scene).
- [ ] README v2 section; _inspection_v2 filled; no git writes; no API key anywhere.
