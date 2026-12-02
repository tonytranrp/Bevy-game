# Body (stage 1): head and torso rebuilt under the cape

Source: `Mesh_0` (Meshy "Crimson Shadow Sentinel", faces -Y, Left = +X). The cloth layer is in `../Cape/`.
The arms (`../Arms`) and legs (`../Legs`) are unchanged.

| Part | File | Tris | Original Mesh_0 tris | Reconstructed | Caps |
|---|---|---|---|---|---|
| Head | `Head/Body_Head.gltf` | 47,088 | 12,484 | 32,428 (894 cm²) | 2,176 (planar neck cap) |
| Torso | `Torso/Body_Torso.gltf` | 281,638 | 239,069 (incl. 100 fill) | 37,566 (803 cm²) | 5,003 (neck + 2 arm + 2 hip + 3 pouch) |

Pivots: Head at the neck-cap centre (0, 0.022, 0.662), Torso at (0, −0.002, 0.009). `Body_Separated.blend` is standalone.

## Materials (v3, after the PBR review)
Original faces keep `Material.001`, the Meshy atlas: `textures/Image_0.jpg` (base colour), `texture_0_metallic-texture_0_roughness.png`
(metallic/roughness) and `Image_2.png` (normal map).

Reconstructed faces use one constant PBR material per part, with **no textures and no normal map**:
- `Body_Patch_Head`: base colour (linear) 0.0236 / 0.0204 / 0.0225, roughness 0.414, metallic 0.001.
- `Body_Patch_Torso`: base colour (linear) 0.0163 / 0.0167 / 0.0184, roughness 0.406, metallic 0.0015.

These values are the means of the original atlas in the 2 cm band of original faces around the patch (60k area-weighted samples).

Why not reuse the original atlas UVs? Projecting the nearest original UVs onto the patch was measured and rejected:
- Only 1-2 % of patch faces would keep a UV density within ×3 of the original.
- 94-97 % would be degenerate (UV area below 1/10 of the original density).
- 68-83 % of the patch area is more than 2 cm from any original face.

The v2 tiled texture crop did not shine because of its colour (luminance was only −0.004 / +0.0005 off). It looked crinkled
because its upscaled 72-px crop and normal map gave about 1.3° of blotchy normal noise. It looked glossy because its roughness was
0.04-0.05 below the armour.

**4-channel check, 2 cm band, patch minus band:**

| Part | Version | Base luminance (linear) | Roughness | Metallic | Normal-map deviation |
|---|---|---|---|---|---|
| Head | v2 | −0.0042 | −0.049 | +0.0105 | +0.55° |
| Head | v3 | +0.0001 | 0.000 | 0.000 | −0.82° (flat) |
| Torso | v2 | +0.0005 | −0.041 | +0.0103 | +0.38° |
| Torso | v3 | +0.0001 | +0.001 | +0.000 | −0.94° (flat) |

The band itself varies: luminance std 0.009-0.015, roughness std 0.04-0.05, normal-map deviation mean 0.8-0.9°.
The constant patch reproduces the mean of every channel but not that fine variation (see Known limitations).

**Shading across the cut**: one geometric normal field spans the cut. It is blended into the Mesh_0 custom normals over 4 rings
on the original side, because the Mesh_0 normals there still lean toward the removed cloth rim. Head and torso use a *joint*
normal field near the neck ring.

## Geometry
1. **Contact rims removed.** A 12-32 mm hidden band of Mesh_0 faces next to the cloth crease moved to the cape:
   - its normals curl 20-60° toward the cloth, its exposure median is 0, and its roughness is 0.42-0.45 against 0.36-0.41 for armour;
   - its width was set adaptively: +10 mm wherever an earlier pass measured a seam normal jump above 25-30°.
2. **G1 thin-plate fairing.** Minimise Σ|L x|² (normalised cotan Laplacian) with the surrounding original surface fixed.
   - Head and torso are faired jointly across the neck ring.
   - Head prior: an ellipsoid dented only by a dilated, smoothed hood-clearance deficit.
   - In v3 the head prior starts 15 mm from the mask and ramps in over 40 mm (v2: 5 mm / 20 mm). This removed the head-side lip.
   - Cloth clearance uses smoothed pins (3.8 mm under the outer cloth, ramp 0.08·d + 10·d²). On the head it is 1.6 mm: the hood
     underside is allowed to come closer, so the head keeps its shape and the hood gets thinner instead.
   - A final pass removes all self-intersections of reconstructed faces.

## Review round 2: per item, before → after
1. **Material**: see the table above. In PBR the patch is now the same dark, matte-satin tone as the armour and no longer shows the
   crinkle (`body_9x_review2_pbr_before_after.png`).
2. **Head-side lip**: head seam normal jump went from median 22.5° / p90 49.0° (v2) to **14.1° / 22.5°**.
3. **Upper back**: seam normal jump went from median 11.0° / p90 18.1° (v2) to **11.3° / 17.4°**. The two bumps in the review
   (left of centre and the right shoulder blade) were remnants of the original curl; the rim was widened there.
   Height of the surface above a 10-iteration smoothed version, within 12 mm of the cut: **p95 1.05 mm, max 2.99 mm** (v1: 2.91 / 4.23 mm).
4. **Chest**: seam normal jump went from median 12.4° / p90 26.2° (v2) to 14.4° / 29.9°, so slightly worse at the cut edge.
   Ridge height went to **p95 0.82 mm, max 2.47 mm** (v1: 2.47 / 4.10 mm).
5. **Flaps**:
   - Left shoulder-back: rebuilt (rim + fairing) as in v2.
   - Right shoulder-back and both front shoulders: **unchanged v1 lens patches**. The Mantle lens patches over these holes (ci 0, 4, 5)
     also border the Arms parts, so the rim cannot be moved without rebuilding the Mantle arm-junction stub. That is stage 2.
     Two fairing attempts failed: one gave 50 self-pairs and a 10.6 mm push on the Mantle side; the other ~300 cloth crossings.

     | Hole | Centre | Bbox | Area |
     |---|---|---|---|
     | Right shoulder-back | (−0.246, 0.077, 0.517) | 55 × 106 × 34 mm | 21.7 cm² |
     | Right front | (−0.236, −0.030, 0.501) | 24 × 19 × 12 mm | 3.6 cm² |
     | Left front | (0.243, −0.029, 0.501) | 27 × 10 × 18 mm | 1.6 cm² |

   - Arms-owned flaps (not editable here), thin sheets under 1.5 mm:
     - `Left_01_Shoulder`: 81.8 mm², 62 faces, centre (0.255, −0.026, 0.501), bbox 7 × 6 × 10 mm, thickness 0.65 mm. This is the
       triangular torn flap at the front of the left shoulder.
     - `Right_01_Shoulder`: 38.1 mm² at (−0.240, −0.036, 0.496), bbox 15 × 6 × 8 mm, thickness 1.17 mm; plus a 40.3 mm² strip at
       (−0.177, 0.037, 0.460), 32 mm long.

Seam normal jump over all cut vertices: median 12.6°, p90 25.1° (v1 65.7° / 111.8°).

## Verification (v3)
- **Watertight**: 0 boundary, non-manifold, inconsistent or degenerate edges. Volumes: Head 0.004149 m³, Torso 0.044049 m³.
- **Original vertices**: max deviation from Mesh_0 is 6.1e-8 m.
- **Shared caps**: rim to torso max 0.049 mm (L_arm 4.87e-5, R_arm 4.54e-5, L_hip 4.46e-5, R_hip 3.84e-5, P_L 4.47e-5,
  P_Rf 4.54e-5, P_Rb 4.46e-5 m).
- **Intersections (real pairs)**: Head self 0, Head–Torso 0, Head–Hood 0. Torso self 6, all original Mesh_0 faces, same as v1.
  Torso–arms 56 (53 coplanar shared caps), Torso–legs 18, Torso–Mantle 389 at the arm-junction stubs (v1 397).
- **Coverage**: same as v1 except 2 faces at the left-back rim / L_arm cap corner, which lost 0.33 mm².
- **glTF re-import**: triangle counts match. The patch materials export as `baseColorFactor` / `roughnessFactor` / `metallicFactor` with no textures.

## Known limitations
- The constant patch material matches the band means but has no scratches or panel-line detail. At close range it reads as a
  smooth, clean plate next to the scuffed armour.
- The cut line on the chest and upper back is still visible at close range as a soft, irregular edge: a 10-15° normal change
  plus the end of the armour's texture detail.
- The three unchanged lens holes and the Arms flaps listed above.

## Pictures (`_inspection/`)
- **PBR (Eevee + `interior.exr`)**:
  - `body_9x_pbr_front_tq.png`, `body_9x_pbr_back_tq.png`, plus the `*_Mesh_0` comparisons;
  - close-ups `body_9x_pbr_{chest,upper_back,head_side,neck_side,head_back,shoulder_L_back,shoulder_R_back}.png`;
  - `body_9x_review2_pbr_before_after.png`.
- **Solid**:
  - `body_9x_closeup_*_{solid,tex}`;
  - `body_9x_review2_v2_vs_v3_solid.png`;
  - `body_9x_review_v1_vs_v2_{A,B,C}.png`;
  - `body_9x_review_sections.png`;
  - `body_8x_reconstruction_v2_patches.png` (current patches, red = reconstructed).

## Stage 2 (cape cloth) - body hole rebuild: NOT done, geometry unchanged
Stage 2 was asked to rebuild the three remaining v1 lens patches (right shoulder-back 21.7 cm², right front 3.6 cm², left front 1.6 cm²)
now that the runtime cape is the cloth mesh (`../Cape/Cloth/`). Four rebuild methods were tried; none met the rules, so `Body_Torso`
and its glTF were **left exactly as in stage 1** (no re-export; the stage-1 numbers above still hold).

| Attempt | Method | Result |
|---|---|---|
| A | normalised-cotan thin plate (bi-Laplacian) on the v1 connectivity, boundary + 2 rings fixed | vertex moves up to 52 / 15 / 2.4 mm, torso-arm BVH overlap pairs 2,098 -> 2,255 (+157), spikes |
| B | explicit uniform thin-plate descent, same connectivity | moves up to 62 / 78 / 3 mm, overlap pairs +93, spikes |
| C | delete patch, hole fill, isotropic refinement, thin plate | degenerate triangles (min angle 0.0°), 216 vertices needed arm-clearance pinning |
| D | Tutte-map remesh + 3D Delaunay flips + sparse thin plate | diverged (min angle p1 0.00°, edges up to 0.5 m) |

**Why**: each hole loop is a slot between the deltoid's lower edge, a thin *original* Mesh_0 skin flap and the torso arm-cap ring.
The v1 patches have 0.03-40 mm edges and min angles down to 0.3°, and the arm cuffs sit 0.4-2 mm away. A G1 surface across the
slot needs the flap removed, and removing it changes original vertices, which the rules forbid.
**Next step**: reclassify the flap faces as removed (as stage 1 did with the contact rims), then fair from the deltoid edge to the
cap ring with the arm cuffs as clearance constraints. At rest the cloth capelet lies over all three spots (as the static mantle did).
The stage-1 exports were backed up to `Downloads/Crimson_Shadow_Sentinel_extracted/stage1_exports_backup/` before stage 2.

### Stage 2, round 2: body holes, second attempt with the relaxed rule - still NOT done
The relaxed rule allowed Body_Torso vertices inside each hole region to be deleted and rebuilt (cap-ring vertices fixed).
Method E:
1. Delete the lens patch plus every non-cap face within 14 mm of it.
2. Condition the boundary. Edges under 0.9 mm were collapsed without moving any cap-ring vertex; long cap-ring edges were split
   with collinear vertices, so the cap shapes stay exact.
3. Triangulate with a constrained Delaunay fill in a projection plane where the loop is simple.
4. Lift the fill onto a thin-plate-spline fit of the surrounding armour, then run an accept-only relaxation with edge flips.

| Hole | Removed faces | New faces | Min angle ≥ 15° | Worst angle | Clearance lift max |
|---|---|---|---|---|---|
| Right shoulder-back | 3,855 | 3,086 | 99.7 % | 7.2° | 8.4 mm |
| Right front | 973 | 753 | 99.9 % | 10.0° | 8.4 mm |
| Left front | 624 | 493 | 99.2 % | 4.9° | 4.1 mm |

Triangle quality and the median G1 seam (3.4°) were met. The attempt still fails on several counts:
- 2 non-manifold edges at pinched boundary vertices;
- 80 intersections with neighbouring torso faces;
- 61 / 109 BVH overlap pairs with `Left/Right_01_Shoulder`;
- seam normal jump p90 of 46.5°, from folds next to the cap rings;
- visible lumps where the arm-clearance lift reaches 8.4 mm.

The ragged pieces visible at these spots are mostly the thin flaps owned by `*_01_Shoulder` (0.65-1.17 mm, see above), which this
task may not touch. `Body_Torso.gltf`, `Body_Separated.blend` and this manifest's geometry numbers are therefore **unchanged**.
Picture: `_inspection/body_r2_holes_current_vs_attempt_solid.png` (top: current, bottom: attempt E).
