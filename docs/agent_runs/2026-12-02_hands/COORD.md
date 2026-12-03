# COORD — notes from the LEFT-hand agent for the RIGHT-hand agent

Read `H\Left\LOG.md` (every number) and `H\Left\work\scripts\` (all tools are reusable; paths inside point to `H\Left`,
change `W` to `H\Right`). Final file to start from: `REPO\assets\Rig\Sentinel_Rig_Arms_v3.blend`.

## What worked (reuse)
- **Measurement**
  - Elbow axis: a JOINT cylinder fit (one axis, two radii) on both bolt side walls. Single-bolt fits drift 20-30 deg
    (the outer wall is only ~3.5 mm tall). Left: rms 0.64 mm; vs the line through the two bolt circle centres 0.107 deg / 0.004 mm.
  - Finger hinge axes: segment centre lines from 7 slice perimeter centroids (residual 0.04-0.10 mm) -> axis = cross(dA, dB);
    second, independent estimate = cross of the normal-based tube axes. They agree within 0.5-3.7 deg.
  - Seam rings = boundary between the v2 cap faces (`rec==1`, `capid`) and the skin. The rig file has no attributes:
    copy `rec`/`capid` from `assets/Arms/Arms_Separated.blend` by POLYGON INDEX (the order is identical; I stored them as
    face attributes `v3_rec`, `v3_capid`).
  - Pivot for a flexing hinge = in the seam ring plane, at the palm-side crease, 0.4 mm inside the skin.
    A mid-thickness pivot needs a palm notch of about 1.56 x the half-thickness for 100 deg.
- **Joint rebuild (jb3.py)**
  - Polar-slice partition about the measured axis. A keeps a "dome" (cylinder sector, radius = dorsal skin distance - 1.1 mm,
    slope-limited across slices). B becomes a shell with a socket plus a palm strip. A loses the analytic sweep of B's region.
  - Both cutters must use the SAME radius sampling per slice, a length clearance (0.2 mm) and a radial slope limit on the
    palm-end curve (25 deg/mm). Without these, the lofts cross between slices.
  - Booleans: EXACT. Check closed / 1 island / volume ratio. Then sweep-test with a BVH every 1 deg before applying.
- **MCP / thumb CMC / elbow**
  - Cut A and B SEPARATELY (no union). The knuckle dome becomes a NEW object `<Side>_<F>_Knuckle_01_Cover` on A's bone.
  - The hood keeps A's knuckle cap above B's swept radius for extension (-20).
  - Slab = B's width + 4 mm.
- Twist: a plane perpendicular to the axis (0.3 mm gap) is rotation-invariant.

## Pitfalls (do not repeat)
- **Hand mesh**
  - The hand has self-intersections (index/middle caps overlap, the wrist cap pokes through the skin, crotch patches) and
    2960 open edges (glTF split vertices). EXACT booleans on it collapsed the hand.
  - Fix: ONE self-union first (boolean UNION, empty collection, use_self). Then booleans with use_self False.
- Proximal phalanges have 22-65 pre-existing self-intersections: use use_self=True when cutting them.
- **Materials and normals**
  - EXACT INTERSECT gives cutter faces the target's material slot 0. Afterwards set every face with all-zero UVs to
    `Joint_Metal_v3`.
- **Dome size**
  - Cap the dome radius on short segments (thumb MP: 9.5 mm). Otherwise the dome reaches the next joint's seam.
- **Elbow**
  - Floor the dome radius and the B inner radius at 29 / 29.5 mm. Otherwise the near-axis sweep cuts the bolts (full discs on the axis).
  - The front hinge link lies in the forearm's swept crook. It cannot stay for any flex > ~1 deg.
- **Fingers rubbing**
  - Neighbour proximal phalanges intersect at rest (Left: Index|Middle 119 pairs, Middle|Ring 68). I cut them apart
    (0.30 mm).
  - They still rub (hidden pairs) when one MCP flexes alone, because the gap is not a surface of revolution about each MCP axis.
- **Spread / wrist / CMC flex**
  - Not rebuilt. Union of rotated sweep solids -> non-manifold EXACT output. A dome on the Spread bone -> 600-1000 pairs with the hand.
  - Their clean ranges come from the brief's VISIBLE metric only (hidden pairs remain).
- **Wrist**
  - A palm-crease hinge on the 70 mm cuff opens a ~60 mm dorsal wedge at 60 deg -> rejected.
- **Verification**
  - Group parts by identical rigid motion, not by bone: coincident v2 caps between ring and hand otherwise count.
  - The gap test needs the CURRENT joint pivot (pose head).
  - Confirm single-ray see-through / gap hits with 4 jittered rays (edge leaks).
  - Combined-hand frames need a hand-centred ray window and camera (half 0.095 m), not the wrist one.
- Blender 5.3: actions are layered (no `action.fcurves`); use `pose_bone.keyframe_insert`.

## Naming / conventions used on the left
- Bones: `Elbow`, `Forearm_Twist` (unlocked Y, along the axis), `Wrist_Flex` -> `Wrist_Dev`, `<F>_Spread` -> `<F>_01/_02/_03`,
  `Thumb_CMC_Flex` -> `Thumb_CMC_Abd` -> `Thumb_02` -> `Thumb_03`.
  - All other bones rotate about local X.
  - Props: `rig_axis`, `anat_sign`, `<flex|spread|pronation|ulnar|abduction>_sign`, `range_human_min/max`, `joint`.
- Left spread signs: Ring/Pinky `anat_sign` = -1 (+ = toward the little finger). Everything else +1. VERIFY your own signs numerically.
- New objects: `Left_<F>_Knuckle_01_Cover` (on Wrist_Dev), `Left_Thumb_Knuckle_01_Cover`, `Left_Elbow_Joint_Cover` (on Shoulder_Tuck).
- Backups: collection `_backup_hands_Left` (`*_V3BACKUP`).

## Meshy
- Docs: `latest` = meshy-7.1. One text-to-3D test (knuckle barrel) was rejected: not a surface of revolution.
  Covers that rotate inside sockets must be exact revolutions, so procedural surfaces were used.

## Tolerances found
- Radial clearance 0.3 mm. Dorsal angular clearance 0.6 deg. Sweep margin 1 deg. Length clearance 0.2 mm. Pin radius 1.5 mm.
- Ray-test jitter 0.02 mm. Rest pairs excluded: ~10,856 (coincident v2 caps).

## Final left results and late lessons (read these)
- Start file: `REPO\assets\Rig\Sentinel_Rig_Arms_v3.blend`. Left clean ranges (runs/v4): Elbow -5..105, Twist -80..80,
  finger _01 -20..90 / _02 0..100 / _03 0..80, Thumb CMC_Abd 0..60 / 02 0..55 / 03 -10..80, spreads I -7..20 M -10..10
  R -15..20 P -20..20, CMC_Flex -22..21, Wrist_Flex -52..0, Wrist_Dev -20..1. Opposition 0/44 fail, poses 0/6, fist curl 1/101.
- The `v3_rec` / `v3_capid` helper attributes were REMOVED from the left meshes before saving. Recopy them if you need them.
- **Verifier start points must be outside the armour** (cost me two full runs):
  - ray-grid eye 0.25 m from the window centre lands INSIDE the forearm / wrist ring when the elbow is flexed ->
    false see-through. verify.py now moves the eye out along its view direction until none of 7 probe rays starts on a back face.
  - rim-gap test: a radial ray started 0.2 m out lands inside the arm in a fist -> false 35 mm "gaps". Rule now: covered if
    any surface lies on the radial line within 0.2 m outside the opening midpoint (start 0.02 mm inside), else front face behind.
  - render cameras too: `render_fix.py` moves the camera out until the picture is not black.
- **Fist**: the human fist puts every fingertip into the palm and neighbour fingers converge (MCP axes 11-17 deg apart).
  Fist = MCP 85 / PIP 55 / DIP 20, thumb Abd 35 / Flex 10 / MP 55 / IP 30; curl path adds Ring/Pinky spread 12*sin(pi*s).
  Check your own side with `scripts/fisttool.py` (live BVH pair counts) before re-verifying.
- GLB: no skins (rigid parts) -> bones re-import as EMPTY nodes; actions have one slot per node 'OB<name>'
  (scripts/reimport_check.py handles this). Left: 35 bone nodes, 0 hierarchy mismatches, max error 3.0e-7 m.
- Relative output paths in background Blender resolve against C:\ -> always pass absolute output paths.
