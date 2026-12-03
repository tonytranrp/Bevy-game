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
