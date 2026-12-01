# Legs - separated leg parts of "Crimson Shadow Sentinel"

Both legs of the Meshy-AI character `Crimson Shadow Sentinel` (`Meshy_AI_Crimson_Shadow_Sentinel_20261201_texture.fbx`, object `Mesh_0`, 1,205,606 triangles, one watertight triangulated surface, one UV map, one PBR material) were separated from the hips down into the **69 user-approved parts**: per leg 7 sections + 6 toe plates + 6 knee features + 8 ankle features + 2 foot features + 3 shin/calf features + 1 thigh feature = 33, plus 3 worn accessories. Every part is a watertight glTF 2.0 file (`.gltf` + `.bin`) sharing one texture folder. `Mesh_0` was never edited (same 602,779 verts / 1,205,606 faces, same bbox, identical vertex-coordinate and UV checksums before and after) and the 42 arm parts / `assets/Arms/` were not touched.

> **Knee v2 (latest):** the knee was re-separated into 15 groove-exact rigid components per leg (85 leg parts in total now). The v1 knee rows in the tables below (`*_03_Knee`, `*_Knee_Bolts_*`, `*_Knee_Disc_*`, `*_Knee_Hinge_Back`, `*_Kneecap`) are historical; see **Knee mechanism v2** at the end of this file.

## Conventions

* **Left / Right = the character's own side.** The character faces **-Y**, so **Left = +X**, **Right = -X** (`_inspection/ZZ_03_left_right_convention_front_labels.png`). Verified numerically: every `Left_*` part has its bbox centre at x > 0, every `Right_*` part at x < 0, `Belt_Pouch_Left` at +X, `Belt_Pouch_Right` and `Right_Thigh_Pouch` at -X.
* **Inner = toward the body midline (smaller |x|), Outer = away from it.** All 16 Inner/Outer pairs verified: the `*_Inner` part's |x| centre is smaller than its `*_Outer` partner's.
* Coordinates in this README and `manifest.json` are **Blender world space, metres, Z-up**. glTF files are Y-up (`(x, y, z)_blender -> (x, z, -y)_gltf`); `pivot_gltf_yup` is already converted.
* Every part keeps its **original world position**: load all 69 files at the origin and the legs + pouches reassemble exactly on the body (and fit together with the 42 arm parts).
* Pivots (node origins): **sections and toe plates** sit at the area-weighted centre of their **proximal cut face** (max distance to that plane 0.4 micrometres). **Features and accessories** sit at the area-weighted centre of their **attachment cap** (the face that was glued to the leg; for a disc/ball this lies on its rotation axis at its base plane). Parts made of two pieces (`*_Knee_Bolts_*`, `*_Ankle_Fin_*`, `Belt_Pouch_Right`) pivot at the centroid of both attachment caps. No vertex was moved in world space.

## Folder layout

```
Legs/
  README.md  manifest.json  Legs_Separated.blend
  textures/     Image_0.jpg (base colour), Image_2.png (normal), texture_0_metallic-texture_0_roughness.png (glTF metal/rough)  - written once, shared
  _inspection/  evidence pictures (before/after, cut lines, height maps, isolated parts, exploded views, comparisons)
  Left/  01_Hip/ 02_Thigh/[Features/] 03_Knee/[Features/] 04_Shin/[Features/] 05_Ankle/[Features/] 06_Foot/[Features/] 07_Heel/
         08_Toes/{Inner,Middle,Outer}/Left_Toe_<Toe>_{01_Base,02_Tip}.gltf
  Right/ (same with the Right_ prefix)
  Accessories/ Right_Thigh_Pouch/ Belt_Pouch_Left/ Belt_Pouch_Right/
```
Texture URIs are relative to each file's real depth: `../../textures/` for files two folders deep (sections, accessories), `../../../textures/` for three (features, toes). All 69 files were parsed after export: buffers match `byteLength`, indices in range, `NORMAL` + `TEXCOORD_0` present, every `images[].uri` resolves into `Legs/textures/`, no stray texture copies. Normal and metal/rough maps stay lossless PNG; base colour stays the original JPEG.

In `Legs_Separated.blend` the parts live in collections `Legs/Left/...`, `Legs/Right/...`, `Legs/Accessories/...` that mirror the folders; `Mesh_0` is hidden; the hidden collection `_leg_work` keeps `LEG_L_work` / `LEG_R_work` (each whole leg right after the hip cut, watertight, before any feature or section cut - use them to redo cuts). Mesh attributes `ofi` (original `Mesh_0` face index, -1 on caps/patches) and `capid` (cut id, tables below) are kept for traceability.

## Method decision (research summary)

Two kinds of cut were needed:

**(A) Section cuts** straight through the leg (hip, thigh/knee, knee/shin, shin/ankle, ankle/foot, heel, toe root, toe separation, toe seams): the proven arm method - compute the plane cross-section, keep only the closed loop(s) around the target limb, split exactly those triangles along the plane, so one closed piece becomes exactly two closed pieces, then cap both sides. Cut-edge positions, UVs and the stored custom corner normals are interpolated on the split edges, so original faces keep texture and shading. Planar caps are triangulated with `mathutils.geometry.tessellate_polygon` (handles holes), flat-shaded, same material, UVs on a uniform dark patch of the base-colour texture (UV ~ (0.586, 0.992), same patch as the arm caps).

**(B) Feature extraction** of raised details moulded onto the same surface (discs, balls, bolts, plates, fins, brackets, straps, rods, pouches). Options compared:

| Technique | Verdict |
|---|---|
| Region growing from a seed bounded by concave creases (dihedral angle / curvature threshold, cf. CGAL SDF + dihedral graph-cut segmentation, region-growing segmentation papers) | Rejected as the cutting tool: on this dense, irregular AI-scan triangulation the base creases are soft and noisy; the border becomes a jagged staircase that does not close cleanly, and nothing gets capped. Used only conceptually (feature = region above the crease). |
| Boolean with a primitive cutter | Rejected (as for the arms): slow on 200 k-tri operands, re-tessellates, cuts everything the cutter touches. |
| Primitive fit + cut (sphere/star-shaped cut around balls) | Implemented and tested (`_inspection/90_*`, knee ball trials). Works but the scan balls are not true spheres; a sphere surface either leaves skin on the base or bites into it. Not used for the final parts. |
| **Planar cut at the feature base (chosen for discs, balls, bolts, kneecap, fins, front plate, Achilles bracket)** | For each feature the cut normal is searched within 30 deg of the outward axis and the plane is moved inward in 0.5-1 mm steps; the deepest offset at which the section loop around the feature is still **closed, isolated and not growing abruptly** is the feature's base. Gives an exact, watertight split, a flat back cap on the feature and a flat patch on the base that sits at the crease level. |
| **Height-field / cylindrical relief cut with an inpainted background surface (chosen for straps, pistons, shin plate, hinge bracket, foot bolts, cf. relief-extraction literature)** | The leg surface is sampled as a height map (planar view) or as an outer-radius map around the local leg axis (cylinder). Inside a cookie-cutter mask around the feature the base surface is reconstructed by interpolation across the mask (row/column/harmonic) and limited to `max(interpolated base, smoothed surface - t)`; the cut surface is that background +0.8-1.1 mm. The zero set of `f = height - background` is cut exactly on the mesh (edge crossings found by bisection), and both sides are capped with a **curved patch that lies on the background surface** (constrained Delaunay triangulation in the map's 2D parameterisation with interior Steiner points every 2.5-5 mm, lifted onto the background surface). The base part therefore gets a smooth closed patch that follows the surrounding leg surface; the feature gets the same patch, reversed, as its back cap. |

Comparison on this mesh: planar cuts are the most robust and keep the most original triangles; relief cuts are needed where the base is curved under a long feature (a planar cut through a strap wrapping round the thigh would slice the thigh). Both keep original faces bit-exact except where a face is split by the cut (UVs/normals interpolated on the split).

Sources: [CGAL - Triangulated Surface Mesh Segmentation (SDF + dihedral/concavity graph cut)](https://doc.cgal.org/latest/Surface_mesh_segmentation/index.html), [Fast and efficient mesh segmentation based on improved region growing](http://www.amjcu.zju.edu.cn/amjcub/2010-2019/201404/468-480.pdf), [Hierarchical mesh segmentation using negative curvature and dihedral angle](http://www.inass.org/2017/2017103116.pdf), [Liu, Martin, Langbein, Rosin - Background surface estimation for reverse engineering of reliefs](https://rosinpl.github.io/resources/papers/background-IJCC.pdf), [Zatzarinni, Cohen-Or, Shamir - Relief analysis and extraction (SIGGRAPH Asia 2009)](https://dl.acm.org/doi/10.1145/1618452.1618482), [Blender Python API - mathutils.geometry (delaunay_2d_cdt, tessellate_polygon)](https://docs.blender.org/api/current/mathutils.geometry.html), plus the arm-job sources listed in `assets/Arms/README.md` (bisect + fill, glTF exporter) and live introspection of `mathutils.geometry.delaunay_2d_cdt` and the `export_scene.gltf` RNA in Blender 5.3.

Order of operations per leg: accessories (on the body copy) -> hip cut -> features (so no section cut slices a feature) -> section cuts top to bottom -> toes. Left leg (+X) was done and verified first, the right leg (-X) used the mirrored definitions **re-measured on the right leg** (planar feature depths re-searched; relief masks mirrored and adjusted where the right leg differs).

## The hip "holes"

They are **not** holes and **not** inverted normals. Evidence: (1) 6,415 random rays shot at the hip/buttock region from +X, -X, front and back: the first hit was never a back-facing triangle (0 inverted); (2) the hip crop has 0 duplicated directed edges (consistent winding), the full mesh has 0 non-manifold / 0 boundary edges and a positive signed volume (0.1096 m^3); (3) viewport backface culling is off on the viewport and the material; (4) the "holes" appear only when the `look` camera is framed on a near-zero-size target at <= 1.3 m (`_inspection/00_hip_holes_side_views_zero_size_target_near_clip.png`) and vanish with a properly sized target (`00_hip_holes_side_views_real_target_no_holes.png`, `01_hip_groin_junction_before_6angles_solid.png`). They were camera near-clipping artefacts. No part needed a normal fix; all 69 parts have positive signed volume (outward winding) and 0 inconsistent-winding edges.

## Cuts (Blender world coordinates; plane normals point distally / away from the base)

| id | cut | type | point / definition | normal | placement |
|---|---|---|---|---|---|
| 0 | `ACC_Right_Thigh_Pouch` | plane | (-0.2012, -0.0260, -0.1043) | (-0.9959, +0.0202, +0.0884) | plane parallel to the pouch outer face, 49 mm in from it: last offset before the section starts to shrink (rounded back edges) / merge with the thigh (-53 mm) |
| 1 | `ACC_Belt_Pouch_Left` | plane | (+0.1656, -0.0039, +0.1375) | (+0.9147, -0.0018, +0.4042) | plane parallel to the pouch outer face, 31 mm in: last clean rectangular section before the pouch back fuses with the belt/hip plate (-33..-36 mm) |
| 2 | `ACC_Belt_Pouch_Right_front` | plane | (-0.1640, -0.0485, +0.1272) | (-0.8040, -0.3773, +0.4597) | front pouch on the right hip: plane parallel to its outer face, 41 mm in (merges at -45 mm) |
| 3 | `ACC_Belt_Pouch_Right_back` | plane | (-0.1670, +0.0200, +0.1550) | (-0.7889, +0.5268, +0.3166) | back pouch on the right hip: plane parallel to its outer face, 38 mm in (deforms at -42, merges at -48 mm) |
| 4 | `Left_C0_hip` | plane | (+0.0600, +0.0000, -0.0150) | (+0.4819, +0.0000, -0.8762) | hip line: plane through the groin crease (inner end at the crotch, z=-0.015 at |x|=0.06) rising 0.55 m/m to the outer hip just under the hip plate / above the hip disc; follows the top edge of the back thigh plates |
| 5 | `Right_C0_hip` | plane | (-0.0600, +0.0000, -0.0150) | (-0.4819, +0.0000, -0.8762) | hip line: plane through the groin crease (inner end at the crotch, z=-0.015 at |x|=0.06) rising 0.55 m/m to the outer hip just under the hip plate / above the hip disc; follows the top edge of the back thigh plates |
| 6 | `Left_Knee_Disc_Outer` | plane | (+0.2177, -0.0150, -0.3210) | (+1.0000, +0.0000, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 7 | `Left_Knee_Disc_Inner` | plane | (+0.1037, -0.0122, -0.3115) | (-0.9998, -0.0100, -0.0150) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 8 | `Left_Knee_Bolts_Outer#0` | plane | (+0.2082, -0.0070, -0.2430) | (+1.0000, +0.0000, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 9 | `Left_Knee_Bolts_Outer#1` | plane | (+0.2040, +0.0166, -0.2572) | (+0.9571, +0.2770, +0.0850) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 10 | `Left_Knee_Bolts_Inner#0` | plane | (+0.0905, -0.0127, -0.2526) | (-0.9954, -0.0610, -0.0740) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 11 | `Left_Knee_Bolts_Inner#1` | plane | (+0.0925, +0.0289, -0.2548) | (-0.8970, +0.3700, -0.2420) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 12 | `Left_Kneecap` | plane | (+0.1487, -0.0874, -0.3188) | (+0.2590, -0.9659, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 13 | `Left_Knee_Hinge_Back` | height-field relief | view centre (+0.1550, +0.0600, -0.3100), view dir (+0.0000, +1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.004,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 14 | `Left_Ankle_Front_Plate` | plane | (+0.2001, -0.0285, -0.7578) | (+0.1830, -0.9778, +0.1020) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 15 | `Left_Ankle_Ball_Outer` | plane | (+0.2527, +0.0380, -0.8113) | (+0.9659, +0.0000, +0.2590) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 16 | `Left_Ankle_Ball_Inner` | plane | (+0.1552, +0.0529, -0.8069) | (-0.9659, +0.0000, -0.2590) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 17 | `Left_Ankle_Bolt_Outer` | plane | (+0.2390, +0.0540, -0.7583) | (+0.9659, +0.1830, +0.1830) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 18 | `Left_Ankle_Bolt_Inner` | plane | (+0.1630, +0.0662, -0.7399) | (-0.9091, +0.4041, +0.1010) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 19 | `Left_Ankle_Fin_Outer#0` | plane | (+0.2519, -0.0098, -0.8026) | (+0.8726, -0.4528, +0.1829) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 20 | `Left_Ankle_Fin_Outer#1` | plane | (+0.2195, +0.1035, -0.7928) | (+0.8121, +0.5541, +0.1830) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 21 | `Left_Ankle_Fin_Inner#0` | plane | (+0.1802, -0.0289, -0.8000) | (-0.6858, -0.7278, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 22 | `Left_Ankle_Fin_Inner#1` | plane | (+0.1782, +0.1068, -0.7720) | (-0.7071, +0.7071, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 23 | `Left_Ankle_Achilles_Bracket` | plane | (+0.2000, +0.1073, -0.8100) | (+0.0000, +1.0000, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 24 | `Left_Foot_Bolt_Outer` | height-field relief | view centre (+0.2500, +0.0200, -0.8680), view dir (+1.0000, +0.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.003,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 25 | `Left_Foot_Bolt_Inner` | height-field relief | view centre (+0.1700, +0.0200, -0.8650), view dir (-1.0000, +0.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.003,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 26 | `Left_Calf_Strap` | height-field relief | view centre (+0.1800, +0.0600, -0.6200), view dir (+0.0000, +1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.003,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 27 | `Left_Calf_Pistons` | height-field relief | view centre (+0.1800, +0.0600, -0.6200), view dir (+0.0000, +1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.005,base=row)`, offset 0.0011 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 28 | `Left_Shin_Plate` | height-field relief | view centre (+0.1700, -0.0600, -0.5500), view dir (+0.0000, -1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.003,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 29 | `Left_Thigh_Strap` | cylindrical relief | axis point (+0.1160, -0.0070, -0.0500), axis dir (+0.1600, -0.0440, -0.9861) | - | cylindrical relief cut around the thigh axis: band mask between the strap top groove and bottom step, background interpolated across the band (column-wise), cut 0.8 mm above it |
| 30 | `Left_C1_hip_thigh` | plane | (+0.1144, -0.0066, -0.0400) | (+0.1600, -0.0440, -0.9861) | below the hip/pelvis junction: perpendicular to the thigh axis, under the top cuff of the thigh armour (2.5 cm below the hip cut on the inner side, ~11 cm on the outer side) |
| 31 | `Left_C2_thigh_knee` | plane | (+0.1449, -0.0149, -0.2280) | (+0.1600, -0.0440, -0.9861) | lower edge of the thigh plates, just above the knee bolts and the top of the kneecap (z=-0.25) |
| 32 | `Left_C3_knee_shin` | plane | (+0.1799, -0.0138, -0.4250) | (+0.1550, +0.0640, -0.9858) | below the kneecap (bottom z=-0.405), the knee discs and the hinge bracket end; top of the shin plate |
| 33 | `Left_C4_shin_ankle` | plane | (+0.1911, +0.0358, -0.7163) | (+0.0350, +0.0500, -0.9981) | bottom of the shin plate's ribbed block, above the ankle bolts, front ankle plate and fins |
| 34 | `Left_C5_ankle_foot` | plane | (+0.2100, -0.0602, -0.8007) | (+0.0000, -0.2700, -0.9629) | tilted plane under the ankle mechanism: under the front ankle plate at the front (z=-0.80) and at the heel top at the back (z=-0.845) |
| 35 | `Left_C6_foot_heel` | plane | (+0.2150, +0.0320, -0.9000) | (+0.0000, +1.0000, +0.0000) | front face of the heel block (the arch gap ends at y=+0.03) |
| 36 | `Left_T0_toe_root` | plane | (+0.2350, -0.0943, -0.9250) | (+0.0000, -1.0000, +0.0000) | front edge of the top instep plate, where the toe plates start |
| 37 | `Left_T1_outer_middle` | plane | (+0.2565, -0.1100, -0.9250) | (+1.0000, +0.0000, +0.0000) | groove between the outer claw and the recessed middle toe plate |
| 38 | `Left_T2_middle_inner` | plane | (+0.2360, -0.1050, -0.9250) | (+1.0000, +0.0000, +0.0000) | groove between the recessed middle toe plate and the inner claw |
| 39 | `Left_Toe_Outer_seam` | plane | (+0.2775, -0.1270, -0.9250) | (+0.2681, -0.9634, +0.0000) | seam between base plate and tip plate of the outer claw (visible groove) |
| 40 | `Left_Toe_Middle_seam` | plane | (+0.2460, -0.1083, -0.9050) | (+0.0000, -1.0000, +0.0000) | no seam on the short recessed middle toe plate: cut at 55% of its free length (flag) |
| 41 | `Left_Toe_Inner_seam` | plane | (+0.2074, -0.1280, -0.9250) | (-0.1410, -0.9900, +0.0000) | seam between base plate and tip plate of the inner claw (visible groove) |
| 42 | `Right_Knee_Disc_Outer` | plane | (-0.2170, -0.0150, -0.3210) | (-1.0000, +0.0000, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 43 | `Right_Knee_Disc_Inner` | plane | (-0.1040, -0.0122, -0.3115) | (+0.9998, -0.0100, -0.0150) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 44 | `Right_Knee_Bolts_Outer#0` | plane | (-0.2077, -0.0070, -0.2430) | (-1.0000, +0.0000, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 45 | `Right_Knee_Bolts_Outer#1` | plane | (-0.2053, +0.0170, -0.2571) | (-0.9571, +0.2770, +0.0850) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 46 | `Right_Knee_Bolts_Inner#0` | plane | (-0.0906, -0.0127, -0.2526) | (+0.9954, -0.0610, -0.0740) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 47 | `Right_Knee_Bolts_Inner#1` | plane | (-0.0930, +0.0287, -0.2546) | (+0.8970, +0.3700, -0.2420) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 48 | `Right_Kneecap` | plane | (-0.1491, -0.0888, -0.3188) | (-0.2590, -0.9659, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 49 | `Right_Knee_Hinge_Back` | height-field relief | view centre (-0.1550, +0.0600, -0.3100), view dir (-0.0000, +1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.005,base=row)`, offset 0.0011 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 50 | `Right_Ankle_Front_Plate` | plane | (-0.2004, -0.0304, -0.7576) | (-0.1830, -0.9778, +0.1020) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 51 | `Right_Ankle_Ball_Outer` | plane | (-0.2533, +0.0380, -0.8112) | (-0.9659, +0.0000, +0.2590) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 52 | `Right_Ankle_Ball_Inner` | plane | (-0.1566, +0.0529, -0.8065) | (+0.9659, +0.0000, -0.2590) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 53 | `Right_Ankle_Bolt_Outer` | plane | (-0.2379, +0.0538, -0.7585) | (-0.9659, +0.1830, +0.1830) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 54 | `Right_Ankle_Bolt_Inner` | plane | (-0.1621, +0.0665, -0.7398) | (+0.9091, +0.4041, +0.1010) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 55 | `Right_Ankle_Fin_Outer#0` | plane | (-0.2520, -0.0098, -0.8026) | (-0.8726, -0.4528, +0.1829) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 56 | `Right_Ankle_Fin_Outer#1` | plane | (-0.2202, +0.1040, -0.7926) | (-0.8121, +0.5541, +0.1830) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 57 | `Right_Ankle_Fin_Inner#0` | plane | (-0.1801, -0.0290, -0.8000) | (+0.6858, -0.7278, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 58 | `Right_Ankle_Fin_Inner#1` | plane | (-0.1784, +0.1066, -0.7720) | (+0.7071, +0.7071, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 59 | `Right_Ankle_Achilles_Bracket` | plane | (-0.2000, +0.1069, -0.8100) | (-0.0000, +1.0000, +0.0000) | plane: deepest offset (1 mm steps, normal searched within 30 deg) at which the section loop around the feature is still closed and isolated |
| 60 | `Right_Foot_Bolt_Outer` | height-field relief | view centre (-0.2500, +0.0200, -0.8680), view dir (-1.0000, +0.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.003,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 61 | `Right_Foot_Bolt_Inner` | height-field relief | view centre (-0.1700, +0.0200, -0.8650), view dir (+1.0000, +0.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.003,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 62 | `Right_Calf_Strap` | height-field relief | view centre (-0.1800, +0.0600, -0.6200), view dir (-0.0000, +1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.003,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 63 | `Right_Calf_Pistons#0` | height-field relief | view centre (-0.1800, +0.0600, -0.6200), view dir (-0.0000, +1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.005,base=row)`, offset 0.0011 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 64 | `Right_Calf_Pistons#1` | height-field relief | view centre (-0.1800, +0.0600, -0.6200), view dir (-0.0000, +1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.005,base=row)`, offset 0.0011 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 65 | `Right_Shin_Plate` | height-field relief | view centre (-0.1700, -0.0600, -0.5500), view dir (-0.0000, -1.0000, +0.0000), mask polygon in manifest, inpaint `plate(t=0.003,base=row)`, offset 0.0008 m | - | height-field relief cut (cookie-cutter polygon + offset/background surface) |
| 66 | `Right_Thigh_Strap` | cylindrical relief | axis point (-0.1160, -0.0070, -0.0500), axis dir (-0.1600, -0.0440, -0.9861) | - | cylindrical relief cut around the thigh axis: band mask between the strap top groove and bottom step, background interpolated across the band (column-wise), cut 0.8 mm above it |
| 67 | `Right_C1_hip_thigh` | plane | (-0.1143, -0.0066, -0.0393) | (-0.1600, -0.0440, -0.9861) | below the hip/pelvis junction: perpendicular to the thigh axis, under the top cuff of the thigh armour (2.5 cm below the hip cut on the inner side, ~11 cm on the outer side) |
| 68 | `Right_C2_thigh_knee` | plane | (-0.1449, -0.0149, -0.2280) | (-0.1600, -0.0440, -0.9861) | lower edge of the thigh plates, just above the knee bolts and the top of the kneecap (z=-0.25) |
| 69 | `Right_C3_knee_shin` | plane | (-0.1799, -0.0138, -0.4250) | (-0.1550, +0.0640, -0.9858) | below the kneecap (bottom z=-0.405), the knee discs and the hinge bracket end; top of the shin plate |
| 70 | `Right_C4_shin_ankle` | plane | (-0.1911, +0.0358, -0.7160) | (-0.0350, +0.0500, -0.9981) | bottom of the shin plate's ribbed block, above the ankle bolts, front ankle plate and fins |
| 71 | `Right_C5_ankle_foot` | plane | (-0.2100, -0.0600, -0.8000) | (-0.0000, -0.2700, -0.9629) | tilted plane under the ankle mechanism: under the front ankle plate at the front (z=-0.80) and at the heel top at the back (z=-0.845) |
| 72 | `Right_C6_foot_heel` | plane | (-0.2150, +0.0320, -0.9000) | (-0.0000, +1.0000, +0.0000) | front face of the heel block (the arch gap ends at y=+0.03) |
| 73 | `Right_T0_toe_root` | plane | (-0.2350, -0.0940, -0.9250) | (-0.0000, -1.0000, +0.0000) | front edge of the top instep plate, where the toe plates start |
| 74 | `Right_T1_outer_middle` | plane | (-0.2565, -0.1100, -0.9250) | (-1.0000, +0.0000, +0.0000) | groove between the outer claw and the recessed middle toe plate |
| 75 | `Right_T2_middle_inner` | plane | (-0.2360, -0.1050, -0.9250) | (-1.0000, +0.0000, +0.0000) | groove between the recessed middle toe plate and the inner claw |
| 76 | `Right_Toe_Outer_seam` | plane | (-0.2775, -0.1270, -0.9250) | (-0.2681, -0.9634, +0.0000) | seam between base plate and tip plate of the outer claw (visible groove) |
| 77 | `Right_Toe_Middle_seam` | plane | (-0.2460, -0.1086, -0.9050) | (-0.0000, -1.0000, +0.0000) | no seam on the short recessed middle toe plate: cut at 55% of its free length (flag) |
| 78 | `Right_Toe_Inner_seam` | plane | (-0.2074, -0.1280, -0.9250) | (+0.1410, -0.9900, +0.0000) | seam between base plate and tip plate of the inner claw (visible groove) |

Section joint centres (area centroid of the proximal cut face = pivot) are listed per part below.

## Feature boundary definitions

* **Planar features** (knee discs, knee bolt balls, kneecap, ankle balls, ankle bolts, ankle fins, ankle front plate, Achilles bracket): feature = everything above the base plane listed in the cut table; base plane = deepest plane (normal searched within 30 deg, 0.5-1 mm steps) whose section around the feature is still a closed, isolated loop that has not suddenly grown into the leg surface (area jump > 35 %). Left values were re-searched on the right leg: depths differ by 0-3.5 mm (e.g. ankle ball outer 14.0 vs 11.5 mm, front plate 9.0 vs 5.5 mm).
* **Relief features**: feature = surface region inside the cookie-cutter mask that lies more than 0.8-1.1 mm above the reconstructed background (thigh strap: band between the strap's top groove and bottom step, arc -16..+16 cm around the thigh axis; calf strap: 6 x 6 cm rectangle on the calf back; calf pistons: rods + lower sleeve below the strap; shin plate: polygon around the ridged plate down to the ribbed block; hinge bracket: U-shaped polygon; foot bolts: 2.15 cm radius circles).
* Features that straddle section boundaries (pistons -> ankle, shin plate, knee features) were extracted before the section cuts and stay in one piece; their base patches were then split by the section cuts like any other surface.

## Accessories

* `Belt_Pouch_Left`: Pouch hanging on the belt at the left (+X) hip; detached with a planar cut 31 mm inside its outer face (normal (0.915,-0.002,0.404)), the last clean section before the pouch back fuses with the belt/hip plate.
* `Belt_Pouch_Right`: FLAG: on the right (-X) hip the belt carries TWO pouches (front and back); both are in this one part (planar cuts 41 mm and 38 mm inside their outer faces). Pivot = area centroid of both attachment caps.
* `Right_Thigh_Pouch`: FLAG: long magazine pouch on the right (-X) thigh incl. its two top flaps/buckles. Its strap could not be isolated as a separate raised band on the pouch side (it is moulded flush into the thigh armour); the strap band on the back of the right thigh is exported as Right_Thigh_Strap. Detached with one planar cut 49 mm inside (parallel to) its outer face, where its section is still a clean closed rectangle just before it merges with the thigh. Cut made on the body copy before the leg cuts.
* The belt itself, the crotch plate and the pelvis stay on the body (not exported).

## Parts

| object | category | parent | tris | cap/patch tris | pivot (Blender) |
|---|---|---|---|---|---|
| `Belt_Pouch_Left` | accessory |  | 8,872 | 382 | (+0.1536, -0.0022, +0.1648) |
| `Belt_Pouch_Right` | accessory |  | 18,586 | 651 | (-0.1482, +0.0037, +0.1575) |
| `Left_01_Hip` | section |  | 14,178 | 992 | (+0.1033, -0.0098, +0.0088) |
| `Left_02_Thigh` | section |  | 32,184 | 2,482 | (+0.1147, -0.0072, -0.0399) |
| `Left_03_Knee` | section |  | 41,806 | 3,655 | (+0.1457, -0.0170, -0.2278) |
| `Left_04_Shin` | section |  | 41,698 | 8,335 | (+0.1727, +0.0020, -0.4251) |
| `Left_05_Ankle` | section |  | 17,012 | 3,272 | (+0.1966, +0.0387, -0.7160) |
| `Left_06_Foot` | section |  | 21,528 | 2,218 | (+0.2096, -0.0032, -0.8167) |
| `Left_07_Heel` | section |  | 11,670 | 1,485 | (+0.2048, +0.0320, -0.8820) |
| `Left_Ankle_Achilles_Bracket` | feature | 05_Ankle | 1,196 | 511 | (+0.2009, +0.1073, -0.8005) |
| `Left_Ankle_Ball_Inner` | feature | 05_Ankle | 2,420 | 206 | (+0.1587, +0.0389, -0.8197) |
| `Left_Ankle_Ball_Outer` | feature | 05_Ankle | 2,450 | 199 | (+0.2500, +0.0427, -0.8013) |
| `Left_Ankle_Bolt_Inner` | feature | 05_Ankle | 724 | 122 | (+0.1642, +0.0708, -0.7473) |
| `Left_Ankle_Bolt_Outer` | feature | 05_Ankle | 992 | 150 | (+0.2340, +0.0653, -0.7432) |
| `Left_Ankle_Fin_Inner` | feature | 05_Ankle | 1,662 | 382 | (+0.1779, +0.0364, -0.7910) |
| `Left_Ankle_Fin_Outer` | feature | 05_Ankle | 1,844 | 397 | (+0.2333, +0.0391, -0.7849) |
| `Left_Ankle_Front_Plate` | feature | 05_Ankle | 2,290 | 243 | (+0.2113, -0.0264, -0.7577) |
| `Left_Calf_Pistons` | feature | 04_Shin | 11,410 | 3,300 | (+0.1839, +0.0875, -0.6827) |
| `Left_Calf_Strap` | feature | 04_Shin | 3,558 | 1,035 | (+0.1818, +0.1059, -0.5489) |
| `Left_Foot_Bolt_Inner` | feature | 06_Foot | 460 | 168 | (+0.1652, +0.0104, -0.8670) |
| `Left_Foot_Bolt_Outer` | feature | 06_Foot | 1,144 | 406 | (+0.2572, +0.0170, -0.8721) |
| `Left_Knee_Bolts_Inner` | feature | 03_Knee | 1,180 | 207 | (+0.0936, +0.0041, -0.2635) |
| `Left_Knee_Bolts_Outer` | feature | 03_Knee | 1,474 | 263 | (+0.2030, +0.0154, -0.2466) |
| `Left_Knee_Disc_Inner` | feature | 03_Knee | 2,626 | 193 | (+0.1039, -0.0186, -0.3209) |
| `Left_Knee_Disc_Outer` | feature | 03_Knee | 2,842 | 213 | (+0.2177, -0.0127, -0.3185) |
| `Left_Knee_Hinge_Back` | feature | 03_Knee | 7,188 | 1,526 | (+0.1462, +0.0508, -0.3197) |
| `Left_Kneecap` | feature | 03_Knee | 6,128 | 354 | (+0.1758, -0.0802, -0.3289) |
| `Left_Shin_Plate` | feature | 04_Shin | 11,882 | 4,478 | (+0.1846, -0.0507, -0.5503) |
| `Left_Thigh_Strap` | feature | 02_Thigh | 4,134 | 1,561 | (+0.1144, +0.0724, -0.1079) |
| `Left_Toe_Inner_01_Base` | toe |  | 3,688 | 778 | (+0.2048, -0.0943, -0.9164) |
| `Left_Toe_Inner_02_Tip` | toe |  | 4,808 | 140 | (+0.2076, -0.1280, -0.9260) |
| `Left_Toe_Middle_01_Base` | toe |  | 2,302 | 1,853 | (+0.2468, -0.0943, -0.9159) |
| `Left_Toe_Middle_02_Tip` | toe |  | 2,366 | 1,172 | (+0.2470, -0.1083, -0.9218) |
| `Left_Toe_Outer_01_Base` | toe |  | 2,858 | 976 | (+0.2725, -0.0943, -0.9192) |
| `Left_Toe_Outer_02_Tip` | toe |  | 4,284 | 482 | (+0.2766, -0.1272, -0.9250) |
| `Right_01_Hip` | section |  | 14,020 | 1,301 | (-0.1028, -0.0099, +0.0085) |
| `Right_02_Thigh` | section |  | 33,978 | 2,966 | (-0.1129, -0.0076, -0.0395) |
| `Right_03_Knee` | section |  | 43,278 | 3,658 | (-0.1460, -0.0176, -0.2277) |
| `Right_04_Shin` | section |  | 41,922 | 8,181 | (-0.1727, +0.0016, -0.4251) |
| `Right_05_Ankle` | section |  | 16,958 | 3,375 | (-0.1966, +0.0379, -0.7157) |
| `Right_06_Foot` | section |  | 22,466 | 2,330 | (-0.2098, -0.0028, -0.8160) |
| `Right_07_Heel` | section |  | 11,674 | 1,472 | (-0.2051, +0.0320, -0.8815) |
| `Right_Ankle_Achilles_Bracket` | feature | 05_Ankle | 1,366 | 538 | (-0.2017, +0.1069, -0.8017) |
| `Right_Ankle_Ball_Inner` | feature | 05_Ankle | 2,404 | 195 | (-0.1598, +0.0394, -0.8185) |
| `Right_Ankle_Ball_Outer` | feature | 05_Ankle | 2,348 | 207 | (-0.2506, +0.0431, -0.8012) |
| `Right_Ankle_Bolt_Inner` | feature | 05_Ankle | 614 | 112 | (-0.1638, +0.0720, -0.7467) |
| `Right_Ankle_Bolt_Outer` | feature | 05_Ankle | 1,098 | 150 | (-0.2331, +0.0641, -0.7433) |
| `Right_Ankle_Fin_Inner` | feature | 05_Ankle | 1,686 | 383 | (-0.1784, +0.0324, -0.7902) |
| `Right_Ankle_Fin_Outer` | feature | 05_Ankle | 1,976 | 425 | (-0.2344, +0.0329, -0.7835) |
| `Right_Ankle_Front_Plate` | feature | 05_Ankle | 1,934 | 218 | (-0.2129, -0.0286, -0.7627) |
| `Right_Calf_Pistons` | feature | 04_Shin | 11,564 | 3,318 | (-0.1827, +0.0864, -0.6819) |
| `Right_Calf_Strap` | feature | 04_Shin | 2,838 | 943 | (-0.1817, +0.1065, -0.5490) |
| `Right_Foot_Bolt_Inner` | feature | 06_Foot | 856 | 285 | (-0.1663, +0.0081, -0.8789) |
| `Right_Foot_Bolt_Outer` | feature | 06_Foot | 1,012 | 379 | (-0.2574, +0.0171, -0.8720) |
| `Right_Knee_Bolts_Inner` | feature | 03_Knee | 1,116 | 201 | (-0.0938, +0.0048, -0.2633) |
| `Right_Knee_Bolts_Outer` | feature | 03_Knee | 1,270 | 234 | (-0.2040, +0.0139, -0.2472) |
| `Right_Knee_Disc_Inner` | feature | 03_Knee | 2,626 | 206 | (-0.1042, -0.0189, -0.3210) |
| `Right_Knee_Disc_Outer` | feature | 03_Knee | 3,006 | 223 | (-0.2170, -0.0124, -0.3187) |
| `Right_Knee_Hinge_Back` | feature | 03_Knee | 6,740 | 1,518 | (-0.1460, +0.0504, -0.3204) |
| `Right_Kneecap` | feature | 03_Knee | 5,776 | 354 | (-0.1763, -0.0815, -0.3288) |
| `Right_Shin_Plate` | feature | 04_Shin | 11,690 | 4,356 | (-0.1844, -0.0509, -0.5497) |
| `Right_Thigh_Pouch` | accessory |  | 15,006 | 515 | (-0.1981, -0.0151, -0.0722) |
| `Right_Thigh_Strap` | feature | 02_Thigh | 4,882 | 1,736 | (-0.1167, +0.0720, -0.1069) |
| `Right_Toe_Inner_01_Base` | toe |  | 3,654 | 750 | (-0.2049, -0.0940, -0.9164) |
| `Right_Toe_Inner_02_Tip` | toe |  | 5,054 | 135 | (-0.2085, -0.1282, -0.9260) |
| `Right_Toe_Middle_01_Base` | toe |  | 2,260 | 1,787 | (-0.2468, -0.0940, -0.9159) |
| `Right_Toe_Middle_02_Tip` | toe |  | 2,212 | 1,107 | (-0.2470, -0.1086, -0.9229) |
| `Right_Toe_Outer_01_Base` | toe |  | 2,802 | 955 | (-0.2729, -0.0940, -0.9197) |
| `Right_Toe_Outer_02_Tip` | toe |  | 4,394 | 438 | (-0.2767, -0.1272, -0.9247) |

Total: Left 267,986 tris, Right 271,474 tris, accessories 42,464 tris (incl. caps/patches).

## Verification (all numbers measured)

* **Left**: 33 parts, all watertight (0 non-manifold, 0 boundary, 0 inconsistent-winding edges), all with positive signed volume. Leg copy has 206,466 original-surface faces from 206,203 source faces; original-surface area work 0.589894500 m^2 vs parts 0.589894504 m^2 (max per-source-face difference 1.2e-10 m^2). Source faces missing: 0, extra: 0; 197,441 in exactly one part, 8,762 split by a cut.
* **Right**: 33 parts, all watertight (0 non-manifold, 0 boundary, 0 inconsistent-winding edges), all with positive signed volume. Leg copy has 209,110 original-surface faces from 208,587 source faces; original-surface area work 0.577591941 m^2 vs parts 0.577591943 m^2 (max per-source-face difference 6.2e-11 m^2). Source faces missing: 0, extra: 0; 199,742 in exactly one part, 8,845 split by a cut.
* **Global** (everything of `Mesh_0` below z=0.30: 69 parts + remaining body): 571,577 source faces, area 1.599536122 vs 1.599536130 m^2, max per-face difference 1.2e-10 m^2, extra 0. (122,162 faces of the two forearm/hand islands that dip below z=0.30 were outside the working crop and are not part of this job.) Accessory faces that also appear in a leg part are only faces split by the pouch cut planes (area accounted).
* Max distance of any original-surface vertex from the plane of its source triangle: 3.2e-08 m (< 1e-5 required).
* Section/toe pivots: max distance to proximal cut plane 4.4e-07 m.
* All 69 `.gltf` re-imported into a scratch scene with Blender's importer: world bounding boxes and pivots identical to the source objects (max difference 0.0), same triangle counts.
* `Mesh_0` after all work: 602,779 verts, 1,205,606 faces, bbox (-0.5618, -0.2220, -0.9514)..(+0.5617, +0.2236, +0.9505), vertex-coordinate md5 `ebc6e7ab3d1a4b8f665c6faa17f7d398` and UV md5 `26e7b796c82803a1ee7da609c9bc89bb` identical to the start, no modifiers.
* Arm objects: 42 present, names, locations, collections and vertex checksums unchanged.
* Pictures: reassembled parts vs original (`ZZ_01_*` vs `ZZ_02_*`), texture close-up of the knee (`ZZ_10_*` original vs `ZZ_11_*` parts - identical), exploded colour-coded views (`ZZ_99_*`, `L_99_*`), isolated contact sheets (`L_90_*`, `R_90_*`, `ZZ_91_*`).
* Backups: untouched scene `Crimson_Shadow_Sentinel_ORIGINAL_backup.blend`, pre-legs scene `Crimson_Shadow_Sentinel_before_legs_backup.blend` (both in `Downloads/Crimson_Shadow_Sentinel_extracted/`).

## Approximations and flags

* **Toe_Middle seam (both feet)**: the middle toe is a short recessed plate between the two claws with no visible base/tip seam; cut at ~55 % of its free length.
* **Belt_Pouch_Right** contains two pouches (front + back) - the right hip carries two belt pouches, the left only one.
* **Ankle_Fin_*:** each side has a front fin and a back fin; both are in the one part.
* **Kneecap** is cut by one plane 45 mm (left) / 43 mm (right) below its top; the plate's lower side walls are included, the knee joint behind it stays on `*_03_Knee`.
* **Foot bolts** are shallow (0.4-1.5 cm^3); relief cut on a circle of 2.15 cm radius.
* **Right_Thigh_Strap** runs under the thigh pouch and carries a small piece of the flat pouch patch; **Right_Calf_Pistons** carries a few faces of the inner back fin patch.
* **Patches/caps are plain** (uniform dark texture patch); planar ones are flat, relief ones follow the interpolated background surface. They are hidden when parts are assembled.
* Hip cut: plane through the groin crease, normal (+-0.482, 0, -0.876), z=-0.015 at |x|=0.06; the belt and crotch plate stay on the body; the `*_01_Hip` part is the top cuff of the thigh armour.
* Section cut positions were chosen from cross-section profiles, height maps and close-up pictures; some cuts were nudged by 0.3-1.2 mm automatically when the first plane produced a self-touching cap loop (offset recorded in the cut metadata).

## Loading in Bevy (illustrative, not compiled)

```rust
// illustrative only - not compiled. Loading all 69 files at the origin reassembles the legs in place.
let ball = asset_server.load(GltfAssetLabel::Scene(0).from_asset("Legs/Left/05_Ankle/Features/Left_Ankle_Ball_Outer.gltf"));
// spawn `ball` with the scene-root component of your Bevy version (Bevy 0.20: `WorldAssetRoot`)
```
Each glTF node carries its pivot translation, so rotating a part's root entity rotates it about its joint/attachment point.

## File sizes

* `Left`: 7.06 MB
* `Right`: 7.19 MB
* `Accessories`: 1.08 MB
* `textures`: 11.21 MB
* `_inspection`: 28.91 MB
* `Legs_Separated.blend`: 127.03 MB
* `manifest.json`: 0.11 MB
* total `Legs/` (before this README): 182.63 MB

## Knee mechanism v2 (component-exact knee, both legs)

The straight knee band `<S>_03_Knee` and the knee features of v1 were re-separated **from the original surface** into **15 rigid components per knee** that follow the real plate grooves. The 14 old knee entries (`<S>_03_Knee`, `<S>_Knee_Bolts_Outer/_Inner`, `<S>_Knee_Disc_Outer/_Inner`, `<S>_Knee_Hinge_Back`, `<S>_Kneecap`) were replaced by 30 new ones, so the leg set now has **85 parts** (69 - 14 + 30). All other 55 leg parts, `Mesh_0`, the arms and `assets/Arms/` are untouched (proof below). v1 is backed up byte-identical in `Downloads/Crimson_Shadow_Sentinel_extracted/Legs_v1_backup/` (185 files) and the scene before this job in `Crimson_Shadow_Sentinel_before_knee_v2_backup.blend`; the full working scene (v1 knee objects in hidden `Legs_knee_v1_old`, working meshes in hidden `_knee_v2_work`) is `Crimson_Shadow_Sentinel_knee_v2_work.blend` in the same folder.

### How the knee works (inferred from the measured geometry)

![schematic](_inspection/knee_v2_00_mechanism_schematic_measured_pivots.png)

* **Main joint = rotary motor at the disc axis.** The two large ringed discs are coaxial. The knee bend axis is the least-squares line through four measured circle centres (base groove + face ring groove of both discs):
  * Left: point (+0.1618, -0.0167, -0.3200), direction (+0.9874, +0.1137, +0.1102); line-fit residuals 0.307, 0.203, 0.282, 0.178 mm; outer disc base groove r = 46.50 mm (rms 1.28 mm), face ring r = 25.86 mm (rms 0.72 mm); inner disc base groove r = 47.31 mm (rms 1.55), face ring r = 26.63 mm (rms 0.69); axis vs disc normals 4.7 / 1.8 deg.
  * Right: point (-0.1620, -0.0169, -0.3204), direction (-0.9873, +0.1127, +0.1119); line-fit residuals 0.858, 0.693, 0.185, 0.180 mm; outer disc base groove r = 46.29 mm (rms 1.47 mm), face ring r = 25.73 mm (rms 0.69 mm); inner disc base groove r = 46.86 mm (rms 1.38), face ring r = 26.77 mm (rms 0.69); axis vs disc normals 4.8 / 1.7 deg.
* **Thigh side** (rigid with the thigh): `Housing_Upper` (all plates above the disc/knuckle line), the four bolt heads, and the two side knuckles.
* **Shin side** (rotates with the shin about the knee axis): `Housing_Lower` (pointed lower plates, shin-front strip, back side plates), the `Kneecap` shield with its side wings, the `Link_Mount_Lower` bracket and the `Link_End_Knob` that sits on it.
* **Axle**: the discs (motor covers) rotate about the knee axis; their pivot is their own centre on the axis.
* **Rear spring/damper linkage (the "springs on the back middle joint")**: a U-shaped link (`Link_Arms` = two ribbed vertical arms + top bridge + the web between them) hangs from a pin at its top bridge on the thigh; its lower end engages the `Link_End_Knob` pin on the shin; the `Link_Crossblock` (cylinder between the arms at axis height) rides in the window of the link. Measured: bridge pin to knob pin = 118.3 mm (L) / 119.6 mm (R) at 0 deg, but 81.5 / 44.0 / 33.6 / 66.5 mm at 30 / 60 / 90 / 120 deg flexion (L). A rigid two-pin link cannot close this chain, so the rear unit must telescope (spring/damper) - that is the most consistent reading of the "spring" elements. For rigging: parent `Link_Arms` + `Link_Crossblock` to the thigh at the bridge pin and drive them with a damped-track/stretch towards the knob pin, or simply keep them on the thigh (as in the articulation test).
* Polycentric/four-bar readings were checked against the measured pivots (cf. the four-bar knee literature below) and rejected: the two candidate pivot pairs (back bolt <-> knuckle bulb, bridge <-> end knob) change length by about 54 mm and 84 mm during flexion, so neither forms a rigid four-bar link.

### Components per knee

`moves_with`: thigh / shin / axle / linkage / static_to_housing_upper. Pivot = node origin (Blender world coords in `manifest.json`). Tris = total, cap = hidden caps + reconstructed patches, recon = reconstructed (UV-transferred) visible patches. Exactness = seam polyline vs detected groove-bottom points (mean / max mm), crease fraction = share of 1 mm seam samples where a concave groove bottom (>= 0.15 mm deep) was detected; the rest is bridged (length in mm).

| object | moves_with | pivot | tris | cap | recon | mean mm | max mm | crease frac | bridged mm |
|---|---|---|---|---|---|---|---|---|---|
| `Left_Knee_Bolt_Outer_Front` | static_to_housing_upper | (+0.2016, -0.0058, -0.2443) | 1,858 | 634 | 0 | 0.100 | 0.276 | 0.86 | 19 |
| `Left_Knee_Bolt_Outer_Back` | static_to_housing_upper | (+0.1930, +0.0265, -0.2484) | 1,978 | 573 | 0 | 0.096 | 0.267 | 0.67 | 42 |
| `Left_Knee_Bolt_Inner_Front` | static_to_housing_upper | (+0.0974, -0.0183, -0.2616) | 1,844 | 657 | 0 | 0.095 | 0.290 | 0.90 | 13 |
| `Left_Knee_Bolt_Inner_Back` | static_to_housing_upper | (+0.1001, +0.0164, -0.2672) | 1,912 | 658 | 0 | 0.091 | 0.415 | 0.85 | 20 |
| `Left_Knee_Disc_Outer` | axle | (+0.2032, -0.0119, -0.3154) | 6,278 | 1,290 | 0 | 0.101 | 0.319 | 0.90 | 33 |
| `Left_Knee_Disc_Inner` | axle | (+0.1204, -0.0215, -0.3246) | 6,372 | 1,321 | 0 | 0.092 | 0.355 | 0.88 | 33 |
| `Left_Knee_Side_Knuckle_Outer` | static_to_housing_upper | (+0.1908, +0.0427, -0.3266) | 2,758 | 704 | 0 | 0.098 | 0.348 | 0.86 | 23 |
| `Left_Knee_Side_Knuckle_Inner` | static_to_housing_upper | (+0.1300, +0.0339, -0.3368) | 1,974 | 514 | 0 | 0.092 | 0.306 | 0.96 | 6 |
| `Left_Knee_Link_End_Knob` | shin | (+0.1585, +0.0483, -0.3556) | 1,258 | 564 | 0 | 0.109 | 0.294 | 0.89 | 12 |
| `Left_Knee_Link_Crossblock` | linkage (rides on Link_Arms) | (+0.1525, +0.0484, -0.3141) | 1,058 | 463 | 0 | 0.097 | 0.294 | 0.85 | 18 |
| `Left_Knee_Link_Mount_Lower` | shin | (+0.1618, -0.0167, -0.3200) | 1,804 | 578 | 0 | 0.085 | 0.263 | 0.90 | 15 |
| `Left_Knee_Link_Arms` | linkage | (+0.1479, +0.0467, -0.2377) | 6,644 | 1,400 | 0 | 0.102 | 0.393 | 0.91 | 15 |
| `Left_Kneecap` | shin | (+0.1618, -0.0167, -0.3200) | 11,094 | 2,192 | 0 | 0.100 | 0.399 | 0.83 | 65 |
| `Left_03_Knee_Housing_Upper` | thigh | (+0.1618, -0.0167, -0.3200) | 17,786 | 8,505 | 7,536 | realized boundary->seams 0.327 | (p95 0.67) | - | - |
| `Left_03_Knee_Housing_Lower` | shin | (+0.1618, -0.0167, -0.3200) | 21,130 | 7,772 | 6,738 | realized boundary->seams 0.271 | (p95 0.51) | - | - |
| `Right_Knee_Bolt_Outer_Front` | static_to_housing_upper | (-0.2019, -0.0054, -0.2451) | 1,790 | 636 | 0 | 0.078 | 0.269 | 0.88 | 16 |
| `Right_Knee_Bolt_Outer_Back` | static_to_housing_upper | (-0.1927, +0.0250, -0.2488) | 2,056 | 658 | 0 | 0.089 | 0.311 | 0.90 | 12 |
| `Right_Knee_Bolt_Inner_Front` | static_to_housing_upper | (-0.0972, -0.0184, -0.2611) | 1,772 | 667 | 0 | 0.101 | 0.315 | 0.88 | 16 |
| `Right_Knee_Bolt_Inner_Back` | static_to_housing_upper | (-0.1008, +0.0154, -0.2681) | 1,924 | 622 | 0 | 0.092 | 0.345 | 0.83 | 23 |
| `Right_Knee_Disc_Outer` | axle | (-0.2033, -0.0122, -0.3157) | 6,322 | 1,244 | 0 | 0.097 | 0.373 | 0.96 | 13 |
| `Right_Knee_Disc_Inner` | axle | (-0.1206, -0.0216, -0.3251) | 6,482 | 1,368 | 0 | 0.108 | 0.372 | 0.82 | 51 |
| `Right_Knee_Side_Knuckle_Outer` | static_to_housing_upper | (-0.1884, +0.0414, -0.3260) | 2,526 | 635 | 0 | 0.095 | 0.318 | 0.86 | 21 |
| `Right_Knee_Side_Knuckle_Inner` | static_to_housing_upper | (-0.1255, +0.0344, -0.3359) | 2,100 | 516 | 0 | 0.086 | 0.252 | 0.87 | 18 |
| `Right_Knee_Link_End_Knob` | shin | (-0.1587, +0.0492, -0.3548) | 1,248 | 524 | 0 | 0.095 | 0.304 | 0.87 | 15 |
| `Right_Knee_Link_Crossblock` | linkage (rides on Link_Arms) | (-0.1524, +0.0492, -0.3152) | 1,038 | 485 | 0 | 0.089 | 0.334 | 0.88 | 14 |
| `Right_Knee_Link_Mount_Lower` | shin | (-0.1620, -0.0169, -0.3204) | 1,906 | 602 | 0 | 0.095 | 0.305 | 0.85 | 23 |
| `Right_Knee_Link_Arms` | linkage | (-0.1432, +0.0461, -0.2362) | 6,274 | 1,370 | 0 | 0.101 | 0.361 | 0.83 | 27 |
| `Right_Kneecap` | shin | (-0.1620, -0.0169, -0.3204) | 11,574 | 2,301 | 0 | 0.102 | 0.571 | 0.75 | 96 |
| `Right_03_Knee_Housing_Upper` | thigh | (-0.1620, -0.0169, -0.3204) | 17,530 | 8,491 | 7,489 | realized boundary->seams 0.284 | (p95 0.52) | - | - |
| `Right_03_Knee_Housing_Lower` | shin | (-0.1620, -0.0169, -0.3204) | 21,754 | 7,829 | 6,789 | realized boundary->seams 0.300 | (p95 0.61) | - | - |

Totals: Left knee 85,748 tris, Right knee 86,296 tris (v1 knee parts: Left 63,244, Right 63,812 incl. caps). Seam files: `_inspection/knee_v2_seams/<object>_seam.json` (26 files: label-boundary points + nearest working-mesh vertex index, groove-bottom points, crease depth, final seam points, bridged spans). The realized cut boundary lies on average 0.23-0.36 mm from the seam polyline (p95 0.45-1.0 mm): linear zero-set interpolation on ~2 mm triangles plus 8 % edge snapping to avoid slivers.

### Expected components that do NOT exist as separate pieces (evidence)

* **`Knee_Axle_Hub_*`**: the radial height profile of each disc about its axis has exactly one concave crease, the base groove at r = 46-48 mm (mean concavity +43..+61 1/m); between the disc rim (r ~ 37 mm) and that groove the wall falls monotonically (h 21.6 -> 8.4 mm) with no shoulder or second crease. The only other groove is a shallow 0.8 mm decorative ring on the disc face (r = 25.9 / 26.6 mm). So the disc sits directly in the housing; the old planar cut had simply left the lower 4-6 mm of the disc wall on the housing. The disc now goes down to the groove (= the "motor"), no hub part. (`knee_v2_L_02`, `knee_v2_L_06`).
* **`Knee_Link_Arm_Outer/_Inner` as separate parts**: the arms run into the top bridge without any groove (boundary concavity 7 and 37 1/m with 22 % / 57 % crease coverage, versus 55-90 1/m and > 85 % on real grooves); the web between the arms above the crossblock is also continuous with the bridge (7 1/m). They are one rigid U piece -> `Knee_Link_Arms`. Cutting the arms apart would cut through the middle of a plate.
* **`Knee_Spring_*`**: there are no coil springs on the mesh. The ribbed, spring-like vertical elements at the back are (a) the two link arms (in `Link_Arms`) and (b) the stems of the side knuckles. The stem joins its knuckle bulb without a groove (mean concavity 13-39 1/m along the neck, 0-43 % crease coverage), so bulb + stem = one piece (`Side_Knuckle_*`). The spring function is the telescoping rear link (see above).
* **`Knee_Rear_Drum_*`**: the large oval "drums" seen from the back are the two discs seen edge-on (back view x = 0.20-0.235 m = disc x-range; horizontal sections `knee_v2_L_06` show no separate body).
* **`Knee_Link_Mount_Upper`**: the bridge attaches directly to a ~12 mm strip of the housing under the C2 cut; that strip is not groove-bounded on its upper side (it is cut by the old C2 plane) and stays on `Housing_Upper`.
* **`03_Knee_Housing_Core`**: the knee is a closed shell; there is no central body in the geometry, so no core part.
* Added (exists, groove-bounded): **`Knee_Link_Mount_Lower`** (bracket under the knob). The **Kneecap** was re-cut along its groove and now includes its two hexagonal side wings (one continuous plate; v1 had cut it with a plane through the plate).

### Method (exactness protocol)

1. **Working region**: union of the original-surface faces of the 7 old knee parts (caps discarded); faces split only by old feature cuts were restored to the unsplit `Mesh_0` triangle, faces split by the old C2/C3 section planes keep their knee-side pieces, so the outer boundary with `02_Thigh` / `04_Shin` is exactly unchanged (Left 52,674 / Right 53,258 source faces, 1 island each). C2/C3 are capped planar again.
2. **Crease field**: per-edge signed dihedral angle and per-vertex concavity (mean neighbour offset along the normal within 2.5 mm, + = groove) on the vertex/edge index arrays (`knee_v2_L_02`, `_L_03`, `_R_02`).
3. **Component regions**: concave-crease region growing (non-groove vertices with concavity < 15 1/m, components >= 25 vertices) + Meyer watershed on the concavity field = automatic plates (`knee_v2_L_04`); merged plates were split by seeded watershed restricted to the plate, and each split was accepted only if the separating boundary is a real groove. Plates were then grouped into components (`knee_v2_L_05`). The right knee was seeded by mirroring the left labels (median mirror distance 0.9 mm) and re-segmented on its own crease field (`knee_v2_R_05`).
4. **Seam = groove bottom**: the region boundary is resampled at 1 mm; for every sample the surface is sectioned by the plane normal to the boundary and the groove bottom is the deepest point below the +-2.5 mm chord (depth >= 0.15 mm, search +-4 mm). Outliers (> 3.5 mm jump or > 0.6 mm from the running median) are rejected and bridged by interpolating the offsets; the polyline is smoothed with sigma = 0.7 mm. Overlays: `knee_v2_L_10` (incl. the red-line region), `knee_v2_R_10`.
5. **Cut**: zero set of the signed distance to the seam polyline, cut exactly through the triangles (UVs and custom normals interpolated). Components are extracted one by one; groove strips left beside an earlier seam are absorbed by the geodesically nearest remaining region, and seam portions that run along an earlier seam reuse it exactly, so no sliver strips remain between neighbours.
6. **Caps**: every loop is closed by a constrained-Delaunay patch (projection along the component's mean normal, harmonic height), recessed 0.8 mm under the component's own surface so it never shows through; the neighbour receives the same patch reversed (coincident, watertight). The housing halves are separated through the synthetic patches only (harmonic field +1 upper / -1 lower; 0 original faces split) and closed by one joint cap. Housing patches that become visible when parts move got UVs transferred from the nearest original armour faces (`recon` column); hidden caps use the dark cap patch.

### Articulation test

Shin-side parts rotated about the measured axis by 0/30/60/90/120 deg (shin swings backwards), discs rotate in place, thigh-side parts and the rear link stay. Pictures: `knee_v2_L_58`..`_L_63`, `knee_v2_R_60`..`_R_64`. No see-through holes open at any angle (every part is closed; what becomes visible are the recessed patches). Interpenetrations (expected for rigid shells): from 60 deg the upper back plates of the shin and the link mount/knob pass into the rear link and the thigh back; at 120 deg the shin back plates intersect the thigh; the kneecap swings under the knee and its upper edge passes inside the lower thigh front.

### Verification (measured)

* **Left**: 52,674 source faces; original-surface area work 0.117851232 m^2 vs parts 0.117851232 m^2 (|diff| 1.2e-11 m^2, max per source face 7.1e-10 m^2); missing 2 (Mesh_0 micro-triangles < 1e-10 m^2 removed by the degenerate-face cleanup), extra 0, in exactly one part 50,012, split by a seam 2,660; max distance of an original vertex from its source triangle plane 2.0e-07 m.
* **Right**: 53,258 source faces; original-surface area work 0.118497841 m^2 vs parts 0.118497842 m^2 (|diff| 7.2e-10 m^2, max per source face 1.7e-08 m^2); missing 7 (Mesh_0 micro-triangles < 1e-10 m^2 removed by the degenerate-face cleanup), extra 0, in exactly one part 50,662, split by a seam 2,589; max distance of an original vertex from its source triangle plane 2.2e-06 m.
* All 30 parts: 0 boundary, 0 non-manifold, 0 inconsistent-winding edges, 1 island, positive volume. Degenerate faces (< 1e-10 m^2): 0 in 28 parts; 1 (Left) / 3 (Right) original `Mesh_0` micro-triangles remain in `Housing_Upper` (collapsing them broke manifoldness, so they were kept).
* All 30 glTF files re-imported: identical triangle counts, world bbox and pivot difference 0.0; buffers match `byteLength`; `NORMAL` + `TEXCOORD_0` present; every image URI resolves into `Legs/textures/` (not rewritten or duplicated). Note: files in `<S>/03_Knee/` are two folders deep, so they use `../../textures/` (the brief said depth 3 -> `../../../textures`, which would not resolve); `<S>/03_Knee/Features/` use `../../../textures/`.
* Untouched: `Mesh_0` 602,779 verts / 1,205,606 faces, same bbox, coordinate md5 `ebc6e7ab3d1a4b8f665c6faa17f7d398`, UV md5 `26e7b796c82803a1ee7da609c9bc89bb`; all 160 other objects of the scene (non-knee leg parts, accessories, `_leg_work`, arm parts, `Arms_v1_old`, arm work objects, camera, light) have identical vertex/loop/UV/matrix checksums, collections and visibility; file hashes: all 301 files outside the replaced knee files, `manifest.json` and this README are byte-identical (incl. every file in `assets/Arms/`). The v1 knee objects keep their geometry (renamed `*_v1`, hidden collection `Legs_knee_v1_old`).
* Left/Right/Inner/Outer: every `Left_*` knee part has x > 0, every `Right_*` x < 0; each `*_Inner` part has a smaller |x| than its `*_Outer` partner (pivots in the table).
* Manifest: 85 entries (69 - 14 + 30); the 55 kept entries are identical in content; new entries carry the viewer fields plus `moves_with`, `joint_axis`, `pivots`, `seam_files`, `exactness`.

### Decisions taken while you were asleep

* Components follow grooves strictly: where no groove exists (arms/bridge, bulb/stem, disc/hub) nothing was split, even where the brief listed a part.
* Kneecap and discs were re-cut (names kept) because their v1 planar cuts went through the middle of the plate / left the disc wall on the housing.
* Bolts are named Front/Back (front and back heads differ by 32-35 mm in Y but only 4-6 mm in Z).
* Side knuckles: rigid with the thigh (pivot = centre of the bulb). A spring-strut reading (pin at the back bolt, eye on the shin) was tested and rejected: the strut would have to shorten from 80 mm to 26 mm at 60 deg.
* Rear link: modelled as a thigh-pinned telescoping spring/damper unit (see mechanism).
* The narrow shin-front strip below the kneecap (about 17 x 28 mm, separated from the kneecap by a groove of mean concavity 55 1/m) belongs to `Housing_Lower`, not to the kneecap.
* `Legs_Separated.blend` is written with `bpy.data.libraries.write` (compressed) and contains only the leg scene (Mesh_0 hidden, `Legs/...`, hidden `_leg_work` and `_knee_v2_work`), not the arms; the v1 knee objects are not in it.

### Approximations and limitations

* Grooves fade in places; there the seam is bridged by interpolating the groove offsets of the neighbouring samples (bridged mm column). Largest: Right_Kneecap 96 mm and Left_Kneecap 65 mm (the kneecap wing corners merge smoothly into the housing), Right_Disc_Inner 51 mm, Left_Bolt_Outer_Back 42 mm (its upper back side blends into the plate behind it). Right_Kneecap max deviation 0.571 mm (> 0.5 mm target) at one wing corner.
* The kneecap's lowest front tip and the link bridge's top strip were already on `04_Shin` / under the C2 cut in v1; the outer knee boundary was kept exactly, so those bits stay where they were.
* The rear linkage cannot be closed with rigid parts (length change above); the pictures show it following the thigh.
* The crossblock surface is a shallow relief (its cap lies 0.8 mm under it; volume 5e-7 m^3) - it reads as a solid cylinder only from the back.
* Patch UVs are transferred per corner from the closest original face: armour-like at the border, slightly smeared in the middle of large patches. Hidden caps use the dark cap patch.
* Small pre-existing noisy "hair" triangles along some grooves of the AI mesh stay as they are (original geometry).

### Research (sources)

* Segmentation: [Lee et al. 2005, Mesh scissoring with minima rule and part salience](https://cg.postech.ac.kr/papers/mesh_scissoring.pdf); [Shamir 2008, survey on mesh segmentation](https://www.cs.princeton.edu/courses/archive/fall10/cos526/papers/shamir08.pdf); [Lai et al., Fast mesh segmentation using random walks](https://rosinpl.github.io/resources/papers/segmentation-SPM.pdf); [3D mesh segmentation for CAD](https://www.cad-journal.net/files/vol_4/CAD_4(6)_2007_827-841.pdf); [CGAL SDF + graph-cut segmentation](https://doc.cgal.org/latest/Surface_mesh_segmentation/index.html); [Lee/Lee/Shamir/Cohen-Or/Seidel - intelligent mesh scissoring using 3D snakes (geodesic active contours)](https://www.cs.tau.ac.il/~dcor/online_papers/papers/cagd05a.pdf); [Easy Mesh Cutting](https://citeseerx.ist.psu.edu/viewdoc/download?doi=10.1.1.353.4226&rep=rep1&type=pdf); Funkhouser et al. 2004 minimum-cost scissoring and the arms v2 tooling (`assets/Arms/README.md`).
* Knee mechanisms: [Kim/Park/Han 2015, energy-efficient knee joint for load carrying](https://link.springer.com/article/10.1007/s12206-014-1003-8); [4-bar knee assist exoskeleton (IECON 2016)](https://doi.org/10.1109/iecon.2016.7793059); [Han & Hong, spring-assisted parallel four-bar linkages in a humanoid](https://romela.org/wp-content/uploads/2015/05/Development-of-a-full-sized-bipedal-humanoid-robot-utilizing-spring-assisted-parallel-four-bar-linkages-with-synchronized-actuation.pdf); [polycentric knee exoskeleton with electro-hydraulic actuator](https://www.mdpi.com/1424-8220/20/1/211); [bio-inspired knee for a hydraulic quadruped (IIT)](https://iit-dlslab.github.io/papers/khan15icara.pdf).
* Blender API: `mathutils.geometry.delaunay_2d_cdt`, `mathutils.bvhtree`, `bpy.data.libraries.write`, glTF exporter RNA (introspected live in Blender 5.3).

### Most informative pictures

* `_inspection/knee_v2_00_mechanism_schematic_measured_pivots.png`
* `_inspection/knee_v2_L_02_crease_heatmap_concavity_r2.5mm_6views.png`
* `_inspection/knee_v2_L_05_component_map_vertex_labels.png`
* `_inspection/knee_v2_L_10_seam_loops_overlay_outer_redline_back_inner_front.png`
* `_inspection/knee_v2_R_10_seam_loops_overlay_outer_back_inner.png`
* `_inspection/knee_v2_L_51_back_linkage_and_side_knuckles_isolated_6views.png`
* `_inspection/knee_v2_L_50_exploded_colour_coded_15_components.png`
* `_inspection/knee_v2_R_50_exploded_colour_coded_15_components.png`
* `_inspection/knee_v2_L_70_ORIGINAL_Mesh_0_outer_back_front_material.png`
* `_inspection/knee_v2_L_71_REASSEMBLED_parts_same_views_material.png`
* `_inspection/knee_v2_L_62_articulation_090deg_outer_back_below_inner.png`
* `_inspection/knee_v2_R_63_articulation_120deg_outer_back.png`

### File sizes after knee v2

`Left` 7.35 MiB, `Right` 7.47 MiB, `textures` 10.69 MiB (unchanged), `_inspection` 63.1 MiB (37 new `knee_v2_*` pictures + 26 seam files, 0.66 MiB), `Legs_Separated.blend` 105.8 MiB (was 121.1 MiB; compressed, legs only), `manifest.json` 0.15 MiB.
