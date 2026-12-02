# Arms v2 - re-separated arm parts of "Crimson Shadow Sentinel"

Both arms of `Mesh_0` (Meshy AI, 1,205,606 tris, one watertight triangulated surface, one UV map, one PBR material) were **re-separated from the original surface** into **24 parts per arm / 48 parts total**:

* 6 sections: `01_Shoulder`, `02_UpperArm`, `03_Elbow`, `04_Forearm`, `05_Wrist`, `06_Hand`
* 3 elbow features: `Elbow_Bolt_Outer`, `Elbow_Bolt_Inner`, `Elbow_Hinge_Front`
* 15 finger segments: `Thumb_01_Metacarpal/02_Proximal/03_Distal`, `Index|Middle|Ring|Pinky_01_Proximal/02_Middle/03_Distal`

Every part is a watertight glTF 2.0 file (`.gltf` + `.bin`) that keeps its original world position; all parts share one texture folder. v1 (42 parts) is backed up in `Downloads/Crimson_Shadow_Sentinel_extracted/Arms_v1_backup/` (141 files, byte-identical) and stays in git history.

## Conventions

* Left/Right = the character's own side. The character faces -Y, so **Left = +X, Right = -X**. Inner = toward the body, Outer = away from it.
* Coordinates in this file and in `manifest.json` are Blender world space, metres, Z-up. glTF files are Y-up: `(x, y, z)_blender -> (x, z, -y)_gltf` (`pivot_gltf_yup` is already converted).
* Loading all 48 files at the origin reassembles both arms on the body. Each node origin (pivot) sits on the part's joint:
  * sections and fingers: on the centre of their proximal joint (the centre of the spherical joint cap, see below);
  * `04_Forearm`: on the **elbow bolt axis** (midpoint between the two fitted bolt centres);
  * bolts: on the fitted bolt circle centre (on the bolt axis, at the base plane);
  * hinge: on its attachment cap.
  
  No vertex was moved in world space to set a pivot (max pivot error after re-import: 2.9e-8 m).

## Folder layout

```
Arms/
  README.md  manifest.json  Arms_Separated.blend  textures/  _inspection/
  Left/   01_Shoulder/ 02_UpperArm/ 03_Elbow/ 03_Elbow/Features/ 04_Forearm/ 05_Wrist/ 06_Hand/
          07_Fingers/{Thumb,Index,Middle,Ring,Pinky}/Left_<Finger>_<NN>_<Segment>.gltf
  Right/  (same layout, Right_ prefix)
```

* **Texture URIs** are relative to each file's depth: `../../textures/...` for sections and `../../../textures/...` for features and fingers. All 48 files were parsed after export:
  * every image URI resolves;
  * buffer sizes match `byteLength`;
  * `NORMAL` and `TEXCOORD_0` are present;
  * there are no stray texture copies;
  * the normal and metal/rough maps stay lossless PNG, and the base colour stays the original JPEG.
* **`Arms_Separated.blend`** (24.9 MB, compressed) holds only the `Arms/Left/...` and `Arms/Right/...` collections, which mirror the folders. Object names equal the file stems. Mesh attributes:
  * `ofi`: the `Mesh_0` face index, -1 on new faces;
  * `rec`: 0 = original surface, 1 = hidden cap, 2 = reconstructed visible surface;
  * `capid`: the cut or patch id.
* **The full working scene** is saved separately as `Downloads/Crimson_Shadow_Sentinel_extracted/Arms_v2_work.blend` (157.6 MB, too big for git). It contains:
  * hidden collection `Arms_v1_old`, with the 42 v1 objects renamed `*_v1`;
  * hidden collection `_arm_v2_work`, with fresh arm copies, the cape-removed arms and the removed cape/fin geometry.

## Method decision (research summary)

v1 cut every joint with **flat planes** and split the fused fingers with **flat mid-planes**. That produced the slab-like fingers, the specks, the straight elbow band and the cape stubs the user rejected. v2 uses four tools.

1. **Seam-following scalar-field cuts (all joints).**
   * Each joint gets its own frame: a smooth centreline (a robust quadratic fit to crest-based slab centres for fingers, a polyline for the limb), with cylindrical coordinates `(s, theta, r)`.
   * The surface is "unwrapped" by casting rays from the centreline. This gives an `r(s, theta)` relief map and a base-colour map (see `_inspection/v2_plot_*`).
   * Per angle column, the **groove bottom** is detected: the steepest step of `r` (the end of the overlapping plate), then the minimum of `r` within 3.5 mm distal of it, i.e. the concave corner.
   * For upward steps (the forearm plate edges), the concave corner is taken proximal of the step.
   * On the dorsal side of the fingers the search is limited to +-1.5 mm of the side/palm ring, so the cut does not jump to the far end of the recessed dorsal panels.
   * The path is median-filtered and Gaussian-smoothed over theta, then cut **exactly** as the zero set of `f = s - s*(theta)`. Triangles are split along the linearly interpolated zero set (no staircase). Crossings closer than 15 % of an edge are snapped onto the vertex, so no slivers are created. UVs and custom normals are interpolated on the split.
   * This is the "minimum-cost path on concavity" idea (Funkhouser et al. 2004), applied in a parameterised chart.
2. **Joint caps shaped for articulation.** Every section and finger joint is closed with a **spherical dome cap** centred on the joint pivot. The cap is a constrained Delaunay patch in the plane perpendicular to the joint axis, with the radius interpolated harmonically and lifted onto a sphere-like surface. The proximal part gets the convex "ball" and the distal part the matching socket; both use identical vertices. Rotating the distal part about the pivot slides the socket over the ball, so no hole opens. The elbow cap is centred on the bolt axis.
3. **Feature extraction, legs method.**
   * Bolts: the planar base plane is found by lowering the plane until the region grows abruptly; the axis comes from a least-squares circle fit (plane SVD + Kasa + Gauss-Newton refinement) to the cut loop.
   * Front hinge link: a box + plane cookie cut.
4. **Reconstruction of missing or ugly surfaces.**
   * **Finger sides.** The fused web sector of each finger is found from the unwrap (no-hit/over-radius columns), widened by 10 deg and rounded off at the tip. It is deleted and refilled with a patch parameterised in `(theta, s)`:
     * a Hermite profile across the sector from the radius and slope just outside it;
     * then **bi-Laplacian fairing** of all new vertices, with every original vertex fixed (Liepa 2003-style fairing);
     * corner normals on the border are taken from the original corner normals, so there is no shading seam;
     * texture is cloned from a free finger side (mirrored `theta -> sign*|theta|`) with per-vertex donor UVs, falling back to a single-face affine map, so no cross-island smearing.
   * **The slot between two fingers** at the knuckle row is closed on the hand with a faired, textured "crotch" patch.
   * **Cape removal.**
     * The cape sheet is separated by the field `r - (R_arm(theta,s) + 2.5 mm)`, where `R_arm` is extrapolated per angle from the clean surface below.
     * The right elbow fin is detected as faces lying *beyond the first ray hit* from the limb axis (a second surface layer).
     * The holes are filled in a cylindrical chart (harmonic radius).
     * The armour that was hidden under the cape (detected by ray-casting against the removed cape) had smeared texture. It is re-textured by a **cylindrical texture clone**: the same `s`, rotated 115 deg on the left and 145 deg on the right, onto visible armour.

Sources:
* [Funkhouser et al. 2004, Modeling by Example (intelligent scissoring cost)](https://gfx.cs.princeton.edu/pubs/Funkhouser_2004_MBE/MBE.pdf)
* [Lee et al. 2005, mesh scissoring with snakes](https://www.cs.tau.ac.il/~dcor/online_papers/papers/cagd05a.pdf)
* [Ji et al. 2006, Easy Mesh Cutting](https://diglib.eg.org/items/a8af0de9-ea94-4f89-894a-0c518267a74b)
* [Katz & Tal 2003, hierarchical decomposition / fuzzy cuts](https://gfx.cs.princeton.edu/pubs/Katz_2003_HMD/index.php)
* [Liepa 2003 hole filling summary](https://algorithm.tamnd.com/liepa-hole-filling/)
* [bi-Laplacian hole fairing](https://erkaman.github.io/posts/hole_filling.html)
* [circle fitting to 3D points](https://meshlogic.github.io/posts/jupyter/curve-fitting/fitting-a-circle-to-cluster-of-3d-points/)
* [Al-Sharadqah & Chernov, algebraic circle fits](https://arxiv.org/abs/0907.0421)
* [Blender API: mathutils.geometry.delaunay_2d_cdt](https://docs.blender.org/api/current/mathutils.geometry.html)
* [Blender API: bmesh.ops](https://docs.blender.org/api/current/bmesh.ops.html)
* [Data Transfer modifier](https://docs.blender.org/api/current/bpy.types.DataTransferModifier.html)
* [Blender 4.1 normals API change](https://developer.blender.org/docs/release_notes/4.1/python_api/)
* [scipy dijkstra](https://docs.scipy.org/doc/scipy/reference/generated/scipy.sparse.csgraph.dijkstra.html)
* the relief and base-plane feature method of `assets/Legs/README.md`

Analysis ran in the live Blender 5.3 with numpy and a scratch-installed scipy 1.16 (`%TEMP%/arm_v2_scratch`).

## Changes from v1 (answers to the six complaints)

1. **Fingers stuck together / artifacts.**
   * **What was done.** The four fingers are now fully separated along their whole length. The web between them (a noisy, perforated membrane that caused the black specks) was **deleted**: 2,966 original faces on the left hand and 2,840 on the right. Each finger's inner side was **rebuilt** as a rounded, faired, textured surface. Middle and ring fingers have both sides rebuilt; index and pinky have one.
   * **Topology.** Every finger segment is watertight with 0 degenerate faces, 0 loose islands and 0 inverted faces.
   * **Border continuity.** Shading normals are continuous at every rebuild border (border corner normals equal the original corner normals). The geometric dihedral angle across the border has a mean of 13-20 deg and a p95 of 20-35 deg per finger. The original surface itself has a p95 of 12-16 deg, because this AI mesh is noisy at a 2 mm edge length.
   * Pictures: `v2_L_03`/`04` (before), `v2_L_10`/`11`/`12`, `v2_R_04`/`05` (after).
2. **Finger joints not exact.**
   * Every MCP/PIP/DIP boundary is a non-planar ring on the detected groove bottom or plate step.
   * The MCP ring is where the finger's first plate starts below the knuckle cap. The knuckle caps stay on `06_Hand`.
   * Thumb: root seam (where the thumb leaves the palm, an oblique ring), the visible crease (`02_Proximal` start), and the IP estimate (see flags).
   * Seam consistency (raw groove detections vs the smoothed cut path, per joint) is listed in `manifest.json -> seam_exactness_mm`. Mean deviation is **0.07-0.52 mm**, with typical p95 of 0.25-1.0 mm. Single-column maxima of 1-5 mm occur where the groove fades (web columns, dorsal recess ends) and the smoothed path bridges them.
   * Pictures: `v2_plot_L_seams_IMR.png`, `v2_plot_L_seams_PT.png`, `v2_plot_R_seams.png` (detections in orange, cut path in green over the unwrapped relief and texture).
3. **Elbow was a straight band.**
   * The upper-arm/elbow cut follows the lower edge of the upper-arm plates, arching over the bolts. The elbow/forearm cut follows the W-shaped top edges of the pointed forearm plates (`v2_L_15_PLANNED_elbow_seams...`, which mirrors the user's red-line drawing).
   * New features: **outer bolt** (circle fit r = 24.2 mm, rms 0.63 mm on the left), **inner bolt** (r = 27.1 mm, rms 0.27 mm), and the **front hinge link** at the crook.
   * The two bolt centres define the **elbow axis**: left (0.854, 0.068, 0.516) through (0.3081, 0.0290, 0.3342); right (-0.857, 0.075, 0.510) through (-0.3083, 0.0292, 0.3333). The bolt normals agree with this axis within 4 deg.
   * `03_Elbow` is the housing (bolt brackets and the back elbow cop) and stays rigid with the upper arm. `04_Forearm` pivots on the bolt axis, and its proximal cap is a sphere about that pivot.
   * Rotation tests at 0/45/90/120 deg (`v2_L_17`, `v2_L_18`) show no openings: the exposed surfaces are the socket and ball caps. Interpenetration observed: at 90-120 deg the front hinge link (static) and the forearm's front plate edge pass through each other, and the forearm top plates slide into the housing on the crook side. That is expected for a rigid-shell model; nothing is hollow.
4. **Wrist and other joints.**
   * Forearm/wrist and wrist/hand use the same seam-following rings (the gauntlet's lower plate edge, and the concave corner before the hand's raised edge).
   * The hand pivots on the wrist ball centre. `v2_L_21` shows wrist flex +40/-40 deg with the fingers curled about 60 deg in total over the three joints (some copies overlap in that picture).
   * No separate wrist bolts or straps exist on this mesh (`v2_plot_L_uwA_fore`); the cuff is one plain ring, `05_Wrist`.
   * The shoulder/upper-arm boundary follows the step at the top lip of the upper-arm plates, 24-36 mm below the body cut. Below that, this mesh has no horizontal plate seam on the arm (the long plates run from the body cut to the elbow), and there is no shoulder bolt or hinge on the arm side. The deltoid armour belongs to the body.
5. **Cape artifacts.**
   * Removed completely: left stub (2,624 original faces), right stub plus the right elbow fin (10,560 original faces; the fin was the lower tip of the flap, fused to the forearm plate).
   * The holes were rebuilt in a cylindrical chart. The formerly hidden armour (left 3,603 faces, right 5,694 faces) was re-textured with real armour texture instead of the smeared AI texture (`v2_L_07` before, `v2_L_08` and `v2_R_01` after).
   * The right outer bolt keeps 349 reconstructed triangles where the fin was fused to it. Its face texture there is the formerly hidden, lower-quality texture (`v2_R_03`).
6. **More specific parts.** v2 has 3 new elbow features per arm, a cleaner 6-section split that follows plate edges, and 15 finger segments, for 24 parts per arm instead of 21. The legs-style feature method was reused for the bolts.

## Parts (triangles; reconstructed = new visible surface; cap = hidden joint/attachment caps)

| object | category | tris | reconstructed | cap |
|---|---|---|---|---|
| `Left_01_Shoulder` | section | 5,022 | 190 | 2,477 |
| `Left_02_UpperArm` | section | 24,476 | 150 | 3,373 |
| `Left_03_Elbow` | section | 17,792 | 0 | 7,012 |
| `Left_04_Forearm` | section | 34,248 | 0 | 2,663 |
| `Left_05_Wrist` | section | 5,460 | 0 | 2,762 |
| `Left_06_Hand` | section | 18,198 | 162 | 5,363 |
| `Left_Elbow_Bolt_Inner` | feature | 2,890 | 0 | 1,340 |
| `Left_Elbow_Bolt_Outer` | feature | 2,276 | 0 | 1,085 |
| `Left_Elbow_Hinge_Front` | feature | 4,994 | 0 | 2,388 |
| `Left_Index_01_Proximal` | finger | 3,034 | 283 | 1,570 |
| `Left_Index_02_Middle` | finger | 2,360 | 121 | 1,248 |
| `Left_Index_03_Distal` | finger | 1,714 | 0 | 575 |
| `Left_Middle_01_Proximal` | finger | 3,054 | 538 | 1,549 |
| `Left_Middle_02_Middle` | finger | 2,586 | 209 | 1,290 |
| `Left_Middle_03_Distal` | finger | 1,744 | 0 | 589 |
| `Left_Pinky_01_Proximal` | finger | 2,360 | 178 | 1,258 |
| `Left_Pinky_02_Middle` | finger | 1,780 | 46 | 995 |
| `Left_Pinky_03_Distal` | finger | 1,458 | 0 | 453 |
| `Left_Ring_01_Proximal` | finger | 2,652 | 518 | 1,384 |
| `Left_Ring_02_Middle` | finger | 2,236 | 107 | 1,200 |
| `Left_Ring_03_Distal` | finger | 1,626 | 0 | 539 |
| `Left_Thumb_01_Metacarpal` | finger | 2,714 | 0 | 1,797 |
| `Left_Thumb_02_Proximal` | finger | 2,282 | 0 | 1,538 |
| `Left_Thumb_03_Distal` | finger | 1,686 | 0 | 722 |
| `Right_01_Shoulder` | section | 4,778 | 1,024 | 2,356 |
| `Right_02_UpperArm` | section | 25,768 | 872 | 3,267 |
| `Right_03_Elbow` | section | 17,854 | 0 | 7,148 |
| `Right_04_Forearm` | section | 35,870 | 153 | 2,716 |
| `Right_05_Wrist` | section | 5,354 | 0 | 2,770 |
| `Right_06_Hand` | section | 19,202 | 153 | 5,904 |
| `Right_Elbow_Bolt_Inner` | feature | 2,886 | 0 | 1,359 |
| `Right_Elbow_Bolt_Outer` | feature | 3,282 | 349 | 1,222 |
| `Right_Elbow_Hinge_Front` | feature | 4,950 | 0 | 2,355 |
| `Right_Index_01_Proximal` | finger | 3,134 | 312 | 1,649 |
| `Right_Index_02_Middle` | finger | 2,512 | 131 | 1,316 |
| `Right_Index_03_Distal` | finger | 1,758 | 0 | 611 |
| `Right_Middle_01_Proximal` | finger | 3,014 | 504 | 1,603 |
| `Right_Middle_02_Middle` | finger | 2,390 | 188 | 1,288 |
| `Right_Middle_03_Distal` | finger | 1,820 | 0 | 577 |
| `Right_Pinky_01_Proximal` | finger | 2,256 | 180 | 1,280 |
| `Right_Pinky_02_Middle` | finger | 1,948 | 65 | 1,072 |
| `Right_Pinky_03_Distal` | finger | 1,522 | 0 | 508 |
| `Right_Ring_01_Proximal` | finger | 2,882 | 565 | 1,535 |
| `Right_Ring_02_Middle` | finger | 2,298 | 226 | 1,208 |
| `Right_Ring_03_Distal` | finger | 1,784 | 0 | 547 |
| `Right_Thumb_01_Metacarpal` | finger | 2,816 | 0 | 1,985 |
| `Right_Thumb_02_Proximal` | finger | 2,062 | 0 | 1,383 |
| `Right_Thumb_03_Distal` | finger | 1,544 | 0 | 700 |

Totals: Left 148,642 tris (100,970 original, 2,502 reconstructed, 45,170 cap); Right 153,684 tris (102,603 original, 4,722 reconstructed, 46,359 cap).

## Verification (measured)

* **Topology.** All 48 parts have 0 boundary edges, 0 non-manifold edges, 0 inconsistent-winding edges, 1 island, positive volume, and 0 faces with area < 1e-10 m^2 (4 sub-30 µm edges were collapsed and 4 flat triangles were re-split on two parts).
* **Face accounting** (per `Mesh_0` face index, area-based; split faces count in several parts):

  | | Left | Right |
  |---|---|---|
  | Source faces | 99,851 | 109,160 |
  | Area: source = parts + removed, total difference (m^2) | 2.9e-10 | 3.5e-18 |
  | Max per-face difference (m^2) | 8.4e-9 (the 4 collapsed micro-faces) | 0 |
  | Missing | 4 (the collapsed micro-faces) | 0 |
  | Duplicated | 0 | 0 |
  | Source faces in exactly one part | 93,168 | 95,147 |
  | Split by a cut | 2,666 | 2,553 |
  | Entirely removed (cape/fin/web) | 4,017 | 11,460 |
  | Removed cape (+fin) | 2,624 faces / 0.00673 m^2 | 10,560 faces / 0.02407 m^2 |
  | Removed finger web | 2,966 faces / 0.00163 m^2 | 2,840 faces / 0.00182 m^2 |
* **Original geometry.** The maximum distance of any original-surface vertex from its `Mesh_0` triangle plane is 8.5e-7 m (left) and 1.7e-8 m (right), both under 1e-5.
* **Re-export check.** All 48 glTF files were re-read: triangle counts are identical, the world bbox differs by at most 3.0e-8 m, and the pivots by at most 2.9e-8 m.
* **Integrity of everything else.**
  * `Mesh_0` is unchanged: 602,779 verts, 1,205,606 faces, the same bbox, coordinate md5 `ebc6e7ab3d1a4b8f665c6faa17f7d398`, UV md5 `26e7b796c82803a1ee7da609c9bc89bb`, no modifiers.
  * All 69 leg objects plus 2 `_leg_work` objects have identical vertex and matrix checksums and the same collections.
  * No file under `assets/Legs/` was written.
  * The 42 v1 objects (`Arms_v1_old`) have unchanged geometry.
* **Backups.**
  * Scene before v2: `Crimson_Shadow_Sentinel_before_arms_v2_backup.blend`.
  * v1 files: `Arms_v1_backup/` (141 files).

## Approximations and flags

* **Thumb IP (both hands).** The free thumb has one visible crease (used as `02_Proximal` start). There is no second groove (the detector found no consistent minimum, raw std about 5 mm), so the IP ring is placed at 51 % of the remaining length. Left s = 52 mm, right s = 46 mm along the thumb centreline.
* **01_Shoulder** is a thin cuff (24-36 mm below the body cut). The long vertical upper-arm plates are cut at their top lip, because no lower horizontal seam exists.
* **Hidden caps** (joint domes, attachment caps) use the uniform dark cap texture patch. They become visible only when parts are articulated.
* **Front hinge link** is one feature, kept with the elbow housing. It does not rotate with the forearm and interpenetrates it at large flexion.
* **Right outer bolt.** Part of its face was under the cape fin (lower-quality texture, 349 rebuilt triangles).
* **Dorsal joint recesses.** The dorsal PIP/DIP recess (a 3-5 mm wide panel) is assigned to the distal segment. The ring follows the proximal edge of the recess.
* **Arm frames and seam windows** for the right arm were mirrored from the left and **re-measured**: all detections were rerun on the right mesh, and the bolt planes were re-searched with the best circle fit. The right ring centreline was re-fitted from the mirrored left one because the v1-based fit left the surface.

## Loading in Bevy (illustrative, not compiled)

```rust
// illustrative only - not compiled. Loading all 48 files at the origin reassembles both arms in place.
let forearm = asset_server.load(GltfAssetLabel::Scene(0).from_asset("Arms/Left/04_Forearm/Left_04_Forearm.gltf"));
// rotate the forearm entity about the elbow bolt axis (manifest joint_axis) - its origin already sits on that axis
```

## File sizes

`Left` 3.82 MB, `Right` 3.95 MB, `textures` 11.21 MB, `_inspection` 20.2 MB (43 pictures), `Arms_Separated.blend` 24.9 MB, `manifest.json` 0.06 MB, total `Arms/` about 64 MB.

## v3 shoulder rounding

`Left_01_Shoulder` and `Right_01_Shoulder` ended in the flat, tilted body-cut face (30.6 deg to horizontal) with a jagged rim and
leftover fins / nubs. v3 replaces that top with a rounded cap. Nothing else in `Arms/` changed geometrically.
Backup of the four v2 files: `Downloads/Crimson_Shadow_Sentinel_extracted/Arms_shoulder_backup_before_round/` (hash-verified).
Blender copy: `Arms_Separated_v3.blend` (the v2 `Arms_Separated.blend` is untouched).

### Method
1. **Blend line.** In the cut-plane frame the visible wall above the 01/02 seam is only 3.2-17 mm tall, so the blend line is a
   level-set cut `h + b(theta) = 0` placed 1.6 mm above the seam ring (smoothed over theta, crossings snapped at 15 % of an edge,
   sub-0.5 mm loop edges collapsed). The flat cap, the rim and the fins above it are removed. Where the wall strip folds over itself
   (left front-outer corner and left back-outer flare) the strip is dropped down to the seam; the narrow socket tongue around the
   02 plate tip is capped with a small bevelled ridge. The seam ring and the hidden ball cap are not touched.
2. **Cap.** Concentric ring mesh (0.9 mm rings at the blend line growing to 6.5-7.8 mm in the crown). Each direction gets a profile
   that leaves the wall along the real wall tangent (G1) with a circular fillet (radius 0.6 x local rise, <= 6 mm), then the crown is
   a thin-plate (bi-Laplacian) fill inside an 8 mm fillet band, soft-capped 0.4 mm below the old cut plane. Triangles tidied with
   `bmesh.ops.beautify_fill` + `smooth_vert` (band pinned) and projected back on the designed surface; needles at 0.06 mm seam
   micro-edges re-fanned; envelope clamp to <= 0.6 mm outside the old part.
3. **UV / texture.** The atlas has no clean plain plate big enough (largest single-chart clean disc r <= 48 px, needed ~100 x 145 px
   at 0.7-1.0x texel density), so one small set was added (D5): `textures/Arms_ShoulderCap_{basecolor.jpg,metallicRoughness.png,
   normal.png}` (256^2, both islands). Dome UVs: Blender ANGLE_BASED unwrap at the wall texel density (0.93 px/mm). Content:
   image quilting (Efros-Freeman, 40 px patches) of the high-pass detail of plain armour plate from the atlas, luminance-only
   colour detail on the wall-band mean colour, plus a 9 mm fade band that continues the real wall texture across the blend line
   (mirrored copy of the armour just below it, normal detail transported into the dome tangent frame, variance-preserving blend).
   The dome faces use a second material `Arms_ShoulderCap` (second glTF primitive); `Material.001`, nodes, pivots and paths are unchanged.
4. **Normals.** Blend-line vertices use the wall's own corner normals; dome vertices angle-weighted smooth normals (custom normals).

### Metrics (exported files)
| | Left | Right |
|---|---|---|
| Triangles old -> new (limit +25 %) | 5,022 -> 5,716 (+13.8 %) | 4,778 -> 5,906 (+23.6 %) |
| Dome triangles / mean edge | 3,021 / 2.71 mm | 2,796 / 2.69 mm |
| Topology | watertight, 0 non-manifold, 0 winding errors, 1 island | same |
| Self-intersecting face pairs (v2 -> v3) | 0 -> 0 | 44 -> 0 |
| Dome slivers (aspect > 40) / min area | 0 / 2.2e-8 m^2 | 0 / 1.6e-7 m^2 |
| Seam with 02 (shared vertices, float32 local) | 1,170, deviation 0.0, all bit-identical | 1,163, deviation 0.0 |
| Outside the old part, max (limit 1 mm) | 0.48 mm | 0.27 mm |
| Above the old cut plane | 0 | 0 |
| Material removed, max | 11.5 mm | 8.8 mm |
| Crown below old cut plane / mean rise above blend line | 0.78 mm / 8.1 mm | 0.42 mm / 5.4 mm |
| Blend-line depth below old rim | 2.2-17.3 mm | 1.7-10.7 mm |
| Volume | 389,962 -> 332,267 mm^3 | 364,879 -> 327,070 mm^3 |
| Texel density dome / adjacent wall | 0.97 | 0.98 |
| 2 cm band: luminance mean / std diff (limit 10 %) | +1.1 % / -1.0 % | +1.0 % / +7.0 % |
| 2 cm band: roughness / metallic diff | +0.001 / -0.001 | -0.002 / -0.001 |
| 2 cm band: normal detail diff (limit 0.5 deg) | -0.17 deg | +0.07 deg |
| Clearance to v7 torso before -> after | 0.0 mm (78 torso verts inside) -> 0.78 mm, 0 inside | 0.0 mm (89 inside) -> 0.42 mm, 0 inside |
| Clearance to cape mantle | 0.36 -> 1.37 mm | 0.01 mm (16 inside) -> 0.04 mm (1 inside, in the unchanged wall) |
| Clearance to cloth rest pose | 2.67 -> 3.04 mm | 7.71 -> 7.71 mm |
| Clearance to hood | > 50 mm | > 50 mm |

Left/right: the mirrored right dome lies 1.5 mm (mean), 4.6 mm (p95) from the left one; the scan itself is asymmetric
(right walls are 3-5 mm on the outer/front side, left 4-17 mm), so the right cap rises less.

### Limits (honest)
- The envelope rule (no growth > 1 mm) caps the rise at the wall height above the seam, so the cap is a shallow dome (rise 5-8 mm
  over a 90 x 160 mm footprint) with a tight fillet where the wall is only 3-5 mm tall, not a ball-like dome.
- The outline follows the fixed 01/02 seam: the left plate-tip tongue (front-outer) and the left back-outer lobe remain as small
  bevelled tabs (defect log D02/D03).
- Cloth colliders were refit (see `../Cape/Cloth/cloth_spec.json`, version 6); the motion test shows 6.9 mm penetration at
  Torso_back_lower (limit 6 mm) - see the defect log.

### Pictures
`_inspection/v3_shoulder_L_before_after.png`, `v3_shoulder_R_before_after.png`, `v3_shoulder_top_view_before_after.png`,
`v3_shoulder_on_character_before_after.png`, `v3_shoulder_clay_cavity.png`, defect crops `v3_defect_D01..D10_before_after.png`,
log `v3_shoulder_defect_log.md`.
