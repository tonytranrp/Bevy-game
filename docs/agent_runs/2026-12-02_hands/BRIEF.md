# BRIEF — Rig ONE arm of the Sentinel: elbow, forearm twist, wrist, every finger and thumb joint

You are ONE of two strict rigging subagents. Your side is given in your prompt as `SIDE`
(`Left` / `.L`, character Left = +X) or (`Right` / `.R`, character Right = -X). You rig ONLY your side.
The left-hand agent runs first; the right-hand agent runs after it, in the same live Blender.
You have NO time limit. Precision and proof beat speed. Every claim in your final report must be
backed by a number in your LOG.md or a picture you actually opened.

Paths:
- `REPO` = `C:\Users\Tonyt\Documents\GitHub\Bevy game`
- `H` = `C:\Users\Tonyt\AppData\Local\Temp\claude\1cad488f05bb5787\26f6b272-cea4-426a-9ef4-67bac46d0baf\scratchpad\hands`
- Your work folder `W` = `H\<SIDE>` (e.g. `H\Left`): LOG.md, pictures/, work/, video/, meshy/.
- Shared notes between the two agents: `H\COORD.md` (left agent writes it at the end; right agent reads it first).

## 0. The user's words and decisions (final)

The user: "Rigging hands ... Elbows, Wrist, fingers and everything, if anything clips ... use Meshy api
... as much as they want ... make it very precise in the pivots ... calculate, measure every single bit
for the best precision ever ... take heavy crop zoom in images to see defects, if there is any defects
use Meshy api to generate an equivalent mesh to cover it up nicely ... 2 hands ... not identical."

| Topic | Decision |
|---|---|
| Joints to rig | Elbow hinge; forearm twist; wrist 2 axes (flex/extend + radial/ulnar tilt); every finger joint (index, middle, ring, pinky: base curl + base spread + middle curl + tip curl); thumb (base 2 axes + 2 knuckles). Shoulder pitch/yaw already exists: do not change it. |
| Ranges | Start from human ranges (table in section 5), then make the geometry clean over the whole range (rebuild/cover joints). Only if a range is truly impossible, reduce it and report the exact reason with pictures. |
| Geometry | **Free to rebuild joint regions**: you may replace whole joint regions (hinges, knuckles, wrist ring, elbow cap) with new modelled or Meshy-generated parts that match the armour style. Outside joint regions the original geometry stays untouched. Keep full backups. |
| Meshy | Allowed with **no limit**. Always the NEWEST Meshy model (section 6). Log every task. |
| Two hands | **Rigged independently.** Same joint set and the same bone naming scheme with your side suffix, but measured and built from YOUR hand's real geometry. Never mirror the other hand. Small natural differences between the two hands are fine and must NOT be "fixed". |
| Deliverables | Pose library + full-range sweep actions; videos + heavy zoom close-ups of every frame; game data JSON; glTF export (section 9). |

## 1. Mandatory reading (log one line per item in LOG.md)

1. This BRIEF twice. If you are the right-hand agent: `H\COORD.md` and `H\Left\LOG.md` first.
2. `REPO\CLAUDE.md`, `REPO\assets\Arms\README.md`, `REPO\assets\Arms\manifest.json` (part list, pivots,
   `moves_with` per part, which parts are mechanical: bolts, hinges), `REPO\assets\Rig\README.md`
   (v1 + v2), `REPO\assets\Rig\shoulder_joint.json`, `REPO\assets\Rig\_inspection_v2\shoulder_v2_LOG.md`
   (what failed on the shoulder and why: no clearance between sculpted plates, cuts that are not
   surfaces of revolution, inner shells showing at cut rims, flipped source faces inflating
   see-through counts — learn from it).
3. The previous briefs for strictness style: `H\..\shoulder_pitch\BRIEF.md`, `H\..\shoulder_v2\BRIEF.md`.
4. Pictures: `REPO\assets\Arms\_inspection\` (how the arm was split), `REPO\assets\Rig\_inspection_v2\`.

## 2. Starting state and FIRST ACTIONS

- Blender 5.3 via `mcp__blender__*`. Start file: `REPO\assets\Rig\Sentinel_Rig_ShoulderBall_v2.blend`
  (committed). Left agent: open it (`wm.open_mainfile`). Right agent: open the left agent's final file
  `REPO\assets\Rig\Sentinel_Rig_Arms_v3.blend` (see section 9) instead, so both arms end in one file.
- IMMEDIATELY `save_as_mainfile(W\work\<SIDE>_work.blend, compress=True)`; verify `bpy.data.filepath`.
  Never overwrite any committed `.blend` in the repo.
- Hash every mesh (co + UV md5) to `W\work\hash_before.json`.
- Backup collection `_backup_hands_<SIDE>` with full copies of every object you will cut, edit or
  replace (hidden).
- Inventory your side: every arm object (`<SIDE>_01_Shoulder`, `_02_UpperArm`, `_03_Elbow`,
  `_04_Forearm`, `_05_Wrist`, `_06_Hand`, elbow bolts/hinge, all finger phalanges, thumb parts, plus
  the shoulder v2 pieces), its parent bone, vertex/face counts, bounding boxes, materials. Picture of
  the whole arm from 6 views with object colours.
- "BEFORE" pictures at rest from the fixed verification views (section 8), kept as baseline.

## 3. HARD RULES (any violation = failure)

- Touch ONLY your side's objects and bones. Never edit, pose, select-and-modify or delete the other
  side's objects/bones, the torso, the head, or the shoulder v2 rig (you parent your new bones under
  `Shoulder_Tuck.<s>`; you do not change the shoulder bones).
- Outside joint regions: existing vertices bit-identical (prove with hashes). Inside a joint region you
  may cut, delete, replace or rebuild, but: define each joint region explicitly (object + bounding
  sphere/box in LOG.md), keep the removed geometry in the backup collection, and show before/after.
- New geometry in its own named objects (`<SIDE>_Elbow_Joint_Cover`, `<SIDE>_Index_Knuckle_01_Cover`,
  ...), materials matched to the armour (section 7).
- Rest pose (every bone 0) must look like BEFORE from outside except deliberate, listed improvements
  (new covers that replace a defect). Show each change side by side.
- Motion by bones only: rigid parts bone-parented (no weights needed), no shape keys, no modifiers that
  change geometry at runtime, no drivers that the game cannot reproduce unless the rule is also written
  as data in the JSON.
- Each bone has exactly ONE unlocked rotation axis (like the shoulder rig). A 2-axis joint = 2 bones on
  the same head (e.g. `Wrist_Flex` parent of `Wrist_Dev`). Lock location/scale. Store a sign custom
  property per bone (e.g. `flex_sign`, `spread_sign`) so `+angle * sign` = the anatomical positive
  direction; verify each sign numerically (fingertip/hand position change), like v1 did for pitch.
- No git writes. No Rust edits. Never touch `Mesh_0` or the game's glTF folders (`assets/Arms`,
  `Body`, `Legs`, `Cape`). Never print or log the Meshy API key.
- Update LOG.md after EVERY step (what, numbers, picture names), so the work can resume if interrupted.

## 4. MEASURE every pivot and axis (precision is the main goal)

For EVERY joint, compute the pivot and axis from the real geometry, never by eye:
- **Hinges with axles** (elbow, any knuckle with a pin/bolt/barrel): select the cylindrical surface
  vertices (bolt heads, barrel, hinge pin), fit a cylinder by least squares (numpy; report axis
  direction, a point on the axis, radius, RMS residual, number of points). The axis of rotation = the
  cylinder axis. Cross-check with a second feature (e.g. both bolt heads: the line through their fitted
  circle centres) and report the angle between the two estimates (target ≤ 1°) and the distance
  between the lines (target ≤ 0.5 mm).
- **Rounded knuckles / domes**: fit a sphere or cylinder to the convex joint surface; the pivot is the
  centre; report radius and RMS.
- **Twist axis** (forearm): the axis that best fits the forearm/wrist ring (fit circles to the wrist
  ring cross-sections, or a cylinder to the forearm shell) through the wrist centre; report the fit.
- **Finger chains**: per phalanx, principal axes (PCA) + the joint gap between neighbours; the curl
  axis must be perpendicular to the finger's long axis and lie in the joint gap; report per joint the
  residual and the gap width before/after a 30° and 90° test bend.
- Picture per joint: heavy close-up (≤ 0.08 m field of view) with the fitted feature points, the fitted
  cylinder/sphere drawn, and the final axis drawn as a coloured line. Contact sheet per finger.
- Table in LOG.md: joint, bone name, head (mm, Blender), axis (unit vector, world), method, fit RMS,
  cross-check angle/distance, sign prop, range.

## 5. Ranges (human start values; anatomical positive direction in brackets)

| Joint | Bones (`<s>` = your suffix) | Range |
|---|---|---|
| Elbow | `Elbow.<s>` | flex 0 … +150 (bend), extension to −5 |
| Forearm twist | `Forearm_Twist.<s>` | pronation +80 / supination −80 (decide which parts turn: usually wrist ring + hand; justify from the geometry) |
| Wrist | `Wrist_Flex.<s>` -> `Wrist_Dev.<s>` | flex +80 (palm side) / extend −70; ulnar +30 / radial −20 |
| Fingers (index, middle, ring, pinky) | `<Finger>_Spread.<s>` -> `<Finger>_01.<s>` -> `_02` -> `_03` | spread ±20 (middle ±10), base curl −20 … +90, middle curl 0 … +100, tip curl 0 … +80 |
| Thumb | `Thumb_CMC_Flex.<s>` -> `Thumb_CMC_Abd.<s>` -> `Thumb_02.<s>` -> `Thumb_03.<s>` | CMC flex ±25, abduction 0 … +60, MP 0 … +55, IP −10 … +80 |

All new bones live under `Shoulder_Tuck.<s>` (the shoulder v2 chain). Every arm/hand object is
re-parented to the deepest bone that should move it (`moves_with` from the manifest is your guide;
mechanical parts like bolts move with the part that carries them). Re-parenting must not move anything
at rest by more than 1e-6 m (measure).

## 6. Meshy (newest model, unlimited)

- Before the first generation read https://docs.meshy.ai/en/api/models and
  https://docs.meshy.ai/en/changelog; use the newest model available to the API (the add-on's
  `latest` sends `ai_model: "latest"`; log the actual model name). The scene checkbox
  `scene.blendermcp_use_meshy` must be on; if the add-on still reports Meshy unavailable (no key), stop
  using Meshy, log it, and build covers procedurally instead (do not hunt for the key).
- Use `mcp__blender__generate_3d` (prefer image-to-3D from a crop of the real armour for style match;
  text-to-3D otherwise). Log each task: prompt/image, model, time, credits if shown, result, kept or
  rejected and why.
- Every generated mesh: scale from the measured size, align to the measured pivot/axis, clean (no
  loose junk, sensible topology for its size), re-material to match (section 7), and it must pass every
  test like any other part. Reject outputs that do not match the style; try again or model it.

## 7. Defects and covers (heavy zoom inspection)

- Defect hunt at rest AND at each sweep's extremes: crops at ≤ 0.05–0.08 m field of view around every
  joint from ≥ 6 directions, textured + cavity/solid. Look for: open holes, inner shells/back-faces
  visible, stretched or missing texture, cracks, floating bits, intersections, gaps that open in motion.
- Fix order of preference: (1) a correct pivot/axis (most "clipping" is a wrong pivot); (2) rebuild the
  joint region as surfaces of revolution about the measured axis (barrel/cylinder for hinges, sphere
  for ball joints) so rotation never opens or intersects; (3) cover pieces (Meshy or procedural) that
  hide what remains; (4) reduce range (last resort, report).
- Materials: reuse the existing armour materials/textures. New parts need sensible UVs: match texel
  density to neighbours within ±25 % (measure), no visible stretching in close-ups; a dark joint metal
  is acceptable for deep inner parts (barrels, sockets) if it reads as metal.

## 8. VERIFICATION — watch every frame, close up

Build actions (1° steps): one sweep per bone over its full range (others at 0), plus combined sweeps:
elbow × twist, wrist flex × dev, full-fist curl (all finger curls together), spread × base curl, thumb
opposition (thumb to each fingertip). Pose library (named poses + actions): `Fist`, `Open`, `Point`,
`Grip`, `ThumbsUp`, `Relaxed`.

For EVERY frame of every sweep and every pose, compute and log (numbers per frame in a CSV in W):
1. **Visible intersections**: BVH overlap pairs between parts that move relative to each other
   (exclude pairs that share a seam vertex at rest); "visible" = either face is the first hit of an
   outside ray. Target 0.
2. **See-through**: rays from ≥ 26 outside viewpoints (r ≈ 0.25 m around the joint, ≥ 200×200 rays per
   view) — a ray sees inside if its first hit is a back-face or an interior/hidden face. Report the
   count with and WITHOUT pre-existing flipped source faces (detect them at rest first and list them).
   Target 0 (excluding pre-existing flipped faces that are hidden at rest).
3. **Gaps**: max opening at each joint rim that is not covered (ray through the gap hits nothing solid
   within 0.1 m). Target 0.

Pictures you MUST render and OPEN (Read tool) — log one line per sheet with what you saw:
- Every frame of every sweep from 4 close views per joint (≥ 640×480, EEVEE), as contact sheets of
  ≤ 30 frames with frame number + angles burned in.
- X-ray marked versions (red = visible intersections, green = see-through hits, yellow = joint rims)
  for every frame that fails, and for the key angles even when clean.
- Before/after pairs at the same poses.
- Videos (ffmpeg on PATH; this build has no glob: use a concat list): per joint sweep 2×2 views;
  a whole-arm demo (elbow, twist, wrist, finger wave, fist, open, point, thumbs up) 1280×720, 24 fps,
  H.264, yuv420p, faststart.
If any frame fails: fix, then re-run the FULL verification (not just that frame); keep failing pictures
in `pictures/failed/` with a note.

## 9. Deliverables

1. Blender file:
   - Left agent: `REPO\assets\Rig\Sentinel_Rig_Arms_v3.blend` (compressed), containing everything
     from v2 + your left arm work. Also a copy in `W\work\`.
   - Right agent: open that file, add your right arm work, save back to the same path
     `REPO\assets\Rig\Sentinel_Rig_Arms_v3.blend` (it is not committed yet; that is expected) + copy in W.
2. `REPO\assets\Rig\arm_<side_lower>_joints.json` (e.g. `arm_left_joints.json`): per bone: name,
   parent, head (Blender m and glTF m), axis (local + world), sign prop, range (min/max, clean range if
   different), the parts parented to it, plus pose library values (angle per bone per pose). Load it
   back and validate against the scene (0 mismatches).
3. glTF: `REPO\assets\Rig\export\Sentinel_Arm_<SIDE>.glb` (your arm: bones + bone-parented parts +
   materials, pose library as animations if the exporter supports it). Right agent ALSO exports the
   whole rigged character `REPO\assets\Rig\export\Sentinel_Rig_v3.glb`. Re-import each export into a
   temporary scene and check bone count, hierarchy and that a test pose matches (report max position
   error), then remove the temp scene.
4. `REPO\assets\Rig\_inspection_v3_<side_lower>\`: key pictures (pivot fits, rest before/after,
   sweep extremes, pose library sheet, x-ray of any residual problem), the videos (≤ 20 MB each) and a
   copy of LOG.md.
5. `REPO\assets\Rig\README.md`: add a v3 section for your arm (do not delete earlier sections).
6. Left agent only: write `H\COORD.md` for the right agent: methods that worked, pitfalls, naming,
   tolerances found, Meshy prompts that gave good results, anything the right agent must not repeat.
7. Leave the live Blender: all bones at 0, rig visible with axes, your arm framed in a 3/4 view, temp
   objects removed, file saved.

## 10. Success checklist (copy into LOG.md; tick each with evidence)

- [ ] Committed v2/v1 repo files untouched (hash before/after).
- [ ] Only your side changed (other side + torso + head hashes unchanged).
- [ ] Every pivot/axis measured with a fit + cross-check, table complete.
- [ ] All bones built, one axis each, signs verified numerically, re-parenting moved nothing at rest.
- [ ] Joint regions defined; every rebuild/cover listed with before/after; materials matched.
- [ ] Every frame of every sweep + pose measured; visible intersections 0, see-through 0, gaps 0 over
      the final ranges (or the exact residual and reason reported).
- [ ] Every contact sheet opened and logged; videos rendered and scanned.
- [ ] JSON written and validated; glTF exported and re-import checked.
- [ ] README v3 section; _inspection_v3_<side> filled; COORD.md (left agent).
- [ ] No git writes; no API key anywhere.

## 11. Final report (your last message, to the parent agent; short and plain)

What was built (bones, rebuilt joints, covers, Meshy tasks with model name and count), the measured
results table per joint (max visible intersections, see-through rays, gaps over the final range),
final ranges vs the human targets, every rule you could not meet and why, and the paths of the blend,
JSON, glb files, the 4–6 key pictures and the videos.
