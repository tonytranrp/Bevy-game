# Body: head and torso under the cape

## v7 (round 6) - current state

Armour regeneration + cape refit. Node names, pivots, file paths and the shared Mesh_0 atlas material are unchanged; kept original
vertices are bit-identical to v3 (deviation 0.0) and `Mesh_0` is untouched (hash checked at start and end). Every file under
`assets/Arms` and `assets/Legs` is byte-identical (hash checked at start and end).
Backups before this round: `Downloads\Crimson_Shadow_Sentinel_extracted\Body_v6_backup_before_r6\` and `Cape_v6_backup_before_r6\`.
Blender copy: `Body_Separated_v7.blend` (compressed). `Body_Separated.blend`, `_v5` and `_v6` are untouched.

**Meshy (21 paid calls, 459 credits; balance 2,601 -> 2,142):** image-to-image `gpt-image-2-6-sunburst` (13 calls, multi-view and
single full-resolution views) -> `meshy-7.1` multi-image-to-3D (2k) / image-to-3D (4k), texture `meshy-7`, PBR, 4k (8 calls):
3 neck variants, 3 pauldron variants, 3 upper-back variants. Per-call log with task ids and verdicts: scratchpad `v7/meshy_log.md`.
- **Neck:** the procedural rings beat every Meshy neck (crisper, exact fit) and are used; best Meshy neck = `neckA_3d_v2`.
- **Pauldrons:** `paulL_3d_v3` (image-to-3D, 4k) selected, fitted to both shoulders (mirrored for R), voxel-remeshed (0.2 mm) and
  boolean-unioned (MANIFOLD solver) into `Body_Torso`; its PBR is baked and remapped to the original armour statistics.
- **Upper back:** `back_3d_v3` was the best variant but was not integrated (the v6 upper-back layout already matches; D2 is a junction).

### What changed (v6 -> v7)
- **Head - neck rings (D5):** the crumpled neck is replaced by 5 procedural bevelled bands with vertical gap walls and a faired loft into
  the helmet / mask edge. Iteration 2 of the defect hunt changed the ring-stack top from "follow the cheek edge" (kinked fan that
  bunched under the chin) to the highest smooth 2nd-order curve under the loop envelope: the bands are now smooth swept curves.
- **Head - helmet (D6):** designed groove curves (rim, brow arches, crown lines) cut as signed-distance grooves, Taubin-smoothed;
  G1 seam band; untangle; sliver / weld clean-up.
- **Torso - collar (D5):** gorget band + 2 stepped ledges + faired loft (per-column step widths / bevels).
- **Torso - pauldrons (D7):** Meshy pauldrons unioned (see above).
- **Textures:** new faces re-unwrapped and baked (tight / loose rays from the v6 surface and the Meshy PBR); procedural texels get a
  gunmetal material matched to the original 2 cm seam band, AO in the ring gaps and a seamless worn-metal detail (a uniform grain strip
  from the original atlas, mirror-tiled, blended tri-planar in two incommensurate layers). Head 512², torso 1024² (same names as v6).

### Metrics, v3 / v5 / v6 / v7 (failures first)

| | v3 | v5 | v6 | v7 | target | v7 |
|---|---|---|---|---|---|---|
| Seam jump torso median / p90 / max (4 mm) | 5.7 / 19.2 | 13.2 / 42.6 / 105.3° | 9.8 / 35.4 / 87.4° | 9.9 / 37.7 / 98.9° | 5.7 / 12 / 19.2° | **fails** |
| Texel-density jump across the seam, p95, head / torso | - | 8.0x / 3.6x | ~2.0x / 1.8x | 1.26x / 4.14x | <= 1.5x | **torso fails** (original atlas has 4x-dense islands at 12 % of the seam points) |
| Texel density new / adjacent original, head / torso | 1 | 4.8x / 2.8x | 1.21x / 1.39x | 1.12x / 0.79x | 0.7-1.4x | pass |
| Head tris / Torso tris | 47,088 / 281,638 | 71,764 / 377,068 | 70,738 / 375,472 | 58,832 / 368,992 | <= 75k / 380k | pass |
| Seam jump head median / p90 / max | - | 5.5 / 18.0 / 85.1° | 3.9 / 9.5 / 61.0° | 1.5 / 3.9 / 8.4° | 5.5 / 10 / 18° | pass |
| Boundary / non-manifold / winding errors | 0 | 0 | 0 / 0 / 0 | 0 / 0 / 0 | 0 | pass |
| Self-intersections head / torso | 0 / 3 | 0 / 1 | 0 / 1 | 0 / 1 (the original Mesh_0 pair) | 0 / <= 1 | pass |
| Degenerate faces in the new region, head / torso | - | 0 / 11 | 35 / 0 | 0 / 0 | 0 | pass |
| Aspect > 40 in the new region, head / torso | - | 746 / 984 | 48 / 34 | 0 / 0 | 0 new | pass |
| Spike vertices > 2 mm, head / torso | - | 352 / 1,377 | 0 / 0 | 956 / 734 | only on deliberate edges | head: 948 ring/collar edges + 8 other (brow, helmet back); torso: 273 collar + 401 pauldron edges + 60 other - the 68 "other" are not all deliberate (see defect log) |
| Kept vertex deviation | - | 0.0 | 0.0 | 0.0 | 0.0 | pass |
| Clearance of new faces to the arms | - | 5.23 mm | 5.23 mm | 5.70 mm (sampled) | >= 5 mm | pass |
| Head-torso BVH pairs | 163 | 160 | - | 121 (all at the shared cap rim) | as v3 | pass |
| 2 cm band head: lum mean / std, rough, metal, normal | - | - | -0.8 % / +4.0 %, +0.012, +0.002, +0.04° | +0.1 % / +4.4 %, -0.010, -0.0003, -0.42° | ±10 %, ±0.02, ±0.01, ±0.5° | pass |
| 2 cm band torso | - | - | -4.2 % / -6.9 %, +0.014, +0.0002, -0.08° | +0.6 % / -4.7 %, +0.0195, +0.0078, +0.47° | same | pass (roughness close to the limit) |

### Defect hunt (section H) - exit criterion NOT met
Tile-by-tile inspection (4096 px close-ups, 512 px tiles, 25 % overlap, 3x3 sheets, every sheet opened):
iteration 1 = 885 sheets, 642 reports (53 critical / 362 major / 227 minor); iteration 2 (head / neck / collar after the ring redesign) =
375 sheets, 220 reports (14 / 128 / 78); iteration 3 = texture-only change, checked on 1600 px close-ups only. Fixed: the neck-ring fan
(mostly) and the band texture statistics. **Open:** pauldron under-edge / arm-junction shards (RC1), collar-to-chest crumple (RC2), helmet
groove ends (RC3), helmet back-rim crease under the hood (RC4), rivets (RC6), upper-back strap edges (RC8). Local repairs (bi-Laplacian
patch, cut-and-refill) were tried on RC1 / RC2 / RC4 and rejected because they exposed the layered union surfaces. The loop stopped after
iteration 2 on time budget, not on the 10-iteration ceiling. Full log: `_inspection/v7_defect_log.md`.

Pictures: `_inspection/v7_10_threequarter_v3_v6_v7_concept.png`, `v7_11_before_after_{front,back,left,right,top}.png` (v3 / v6 / v7 x
textured / clay / cavity), `v7_12_cu_*.png` (v6 vs v7 close-ups), `v7_13_seam_highlight.png`, `v7_defect_RC5_neck_rings_*`,
`v7_defect_RC7_band_texture_*`, `v7_00_contact_sheet.png`; cape: `../Cape/_inspection/v7_cape_*_r3_vs_v7.png`.

## v6 fix-up (round 5)

Repair pass on v5. The node names, pivots, file paths and the shared Mesh_0 atlas material are the same as v5. Kept original
vertices are bit-identical to v3 (deviation 0.0). Backup of v5: `Downloads\Crimson_Shadow_Sentinel_extracted\Body_v5_backup_before_fixup\` (17 files, hash-verified).
Blender copy: `Body_Separated_v6.blend` (the v5 copy and `Body_Separated.blend` are untouched).

**Meshy:** no API call was made in this round (0 credits). Every change below is local geometry or texture work.

### What changed
- **Topology clean-up of the new faces** (Blender bmesh, new faces only): sliver triangles merged (`weld_verts`) or flipped
  (`rotate_edges`), degenerate faces dissolved. Two dangling fin triangles that the clean-up left behind were removed.
- **Spike / fold smoothing:** local Laplacian + Taubin smoothing of new vertices more than 2 mm off a 3-pass Laplacian-smoothed copy,
  and of the vertices of folded face pairs. This removed the 9.7 mm right-pauldron spike (D3).
- **G1 seam fairing:** cotangent-Laplacian least squares over a band of 15 mm (head) / 25 mm (torso) next to the seam.
  The target is zero curvature at the seam, ramping to the original Meshy detail at the band edge. Kept vertices are fixed.
- **Untangle:** a BVH-based pass removed the self-intersections that the fairing created. Torso: 98 pairs -> 1, the original pair.
- **Seam normals:** kept corners at the seam and within 2 rings blend from the v3 custom normals into the smooth normal of the joined surface.
- **Textures:**
  - Texels the Meshy bake never hit (the seam strip and the neck band) now get a 3D nearest-neighbour transfer from the
    original atlas and from hit texels. In v5 they were filled by UV-space nearest texel, which caused the smears.
  - Low-frequency "cloudiness" was removed from the base colour and roughness.
  - Roughness is raised by 0.06 beyond 4 cm from the seam (less sheen on the big new plates).
  - In the 2 cm band, normal detail, metallic and luminance spread were matched to the original.
  - The texture size was reduced to match the original atlas texel density: head 512², torso 1024². The 2048² masters are in the scratchpad.

### Metrics, v3 / v5 / v6 (seam jump = angle between kept and new mean normals within 4 mm of each seam vertex)

| | v3 | v5 | v6 | target | |
|---|---|---|---|---|---|
| Head tris / Torso tris | 47,088 / 281,638 | 71,764 / 377,068 | 70,738 / 375,472 | <= 75k / 380k | pass |
| Seam jump head median / p90 / max | - | 5.5 / 18.0 / 85.1° | 3.9 / 9.5 / 61.0° | 5.5 / 10 / 18° | max fails |
| Seam jump torso median / p90 / max | 5.7 / 19.2 (same points) | 13.2 / 42.6 / 105.3° | 9.8 / 35.4 / 87.4° | 5.7 / 12 / 19.2° | **fails** |
| Boundary / non-manifold / winding errors | 0 | 0 | 0 / 0 / 0 | 0 | pass |
| Self-intersections head / torso | 0 / 3 | 0 / 1 | 0 / 1 | 0 / <= 1 | pass |
| Spike vertices > 2 mm (new region) | - | 352 / 1,377 | 0 / 0 | 0 | pass |
| Degenerate faces in the new region, head / torso | - | 0 / 11 | 35 / 0 | 0 | **head fails** |
| Aspect > 40 in the new region, head / torso | - | 746 / 984 | 48 / 34 | 0 | **fails** |
| Folded face pairs (> 120°) in the new region, head / torso | - | 581 / 1,370 | 49 / 68 | - | improved |
| Loose parts head / torso | 1 / 2 | 1 / 2 | 1 / 2 | as v3 | pass |
| Clearance of new faces to the arms | - | 5.23 mm | 5.23 mm | >= 5 mm | pass |
| Kept vertex deviation | - | 0.0 | 0.0 | 0.0 | pass |
| 2 cm band, head: luminance mean / std, roughness, metallic, normal-detail delta | - | -, -, +0.019, +0.0023, +0.8° | -0.8 % / +4.0 %, +0.012, +0.0022, +0.04° | ±10 %, ±0.02, ±0.01, ±0.5° | pass |
| 2 cm band, torso | - | -, -, +0.023, +0.015, +0.7° | -4.2 % / -6.9 %, +0.014, +0.0002, -0.08° | same | pass |
| Texel density, new / adjacent original | 1 | 4.8x head, 2.8x torso | 1.21x head, 1.39x torso | 0.7-1.4x | pass |
| Texel-density jump across the seam, p95 | - | 8.0x / 3.6x | about 2.0x / 1.8x (scaled) | <= 1.5x | **fails** |

### Open defects (see `_inspection/v6_defect_log.md`)
- **D5, neck rings / collar flap:** not fixed. The smoothing melted the chewed ring flap on the character's left into a soft crumpled mass.
  It reads no better than v5. The rings need new geometry, either a new Meshy generation or modelled rings.
- **D2, upper-back junction:** the pale fringe is reduced, but a visible junction line remains.
- **D6, brow notch:** softened but still visible.
- **D7, left pauldron under-edge flap:** identical in v5 and v6. It sits where the original arm and torso meet.
- **D8, torso seam jump:** still well above the v3 level.

Pictures: `_inspection/v6_10_threequarter_v3_v5_v6_concept.png`, `v6_11_before_after_*.png` (v3 / v5 / v6 x textured / clay / cavity),
`v6_12_cu_*.png` (v5 / v6 close-ups), `v6_defect_*_before/after.png`, `v6_00_contact_sheet.png`.

## v5: full-height armour

The body under the hood and cape (skull, neck, collar, shoulder tops, upper chest, upper back) is now real raised armour:
a segmented helmet that continues the original mask, layered neck rings, collar plates, pauldrons, upper chest and upper back
plates, with thin red accent lines. The cape layer was moved outward over it (see `../Cape/README.md`, "Body v5 refit (round 4)").
Node names, pivots and file paths are unchanged. v5 was built from v3 (v4 is rejected, below).

**Meshy.** The paid multi-image generation of v4 (task `01a234de-...`) was tried first and aligned to the kept original faces.
Its pauldrons were engraved lines on a smooth dome and its helmet/neck were soft and noisy (`_inspection/` raw renders in the
work folder), so one new generation was made:

| Step | Model | Task id | Credits |
|---|---|---|---|
| Image to 3D from `meshy_01_concept_front.png` | `meshy-7.1`, `geometry_resolution: 4k`, `texture_model: meshy-7`, PBR, 4K, `should_remesh: false` | 01a2353b-cf21-708c-bc7f-c4766b160a1f | 35 |

Balance 2,636 -> 2,601 (this task 35 of the 129 allowed; 106 of the 200 budget used in total). Log, GLB and textures:
`Downloads/Crimson_Shadow_Sentinel_extracted/meshy_body_raw_v5/`.

### Method
1. **Region R (replaced).** `rec == 2` faired faces + original faces that were covered by the static hood/mantle (7 rays per face,
   hit within 8 cm) and are reachable from the faired region without crossing an original plate crease (flood fill stopped at
   vertices whose height above a 12-iteration smoothed surface is > 0.8 mm), limited to 16 cm from the faired region; plus the
   covered shoulder faces down to a 6 mm band around the arm caps; minus every face within 4 mm of an arm cuff. The kept region was
   then morphologically opened (7 mm head, 12 mm torso) and the seam cut along the 0.5 level set of a heat-diffused indicator
   (scale 10 mm), so the seam is a smooth curve. Kept: the mask, chest plates, centre strap, ribs, abdomen, belt, pouches, the lower
   back, all caps. Pictures: `_inspection/v5_00_region_R_*.png`.
2. **Alignment.** Similarity ICP of the Meshy bust to the kept faces (head: rigid, mask only; torso: similarity, kept faces of the
   upper body), then a non-rigid Nadaraya-Watson displacement field (sigma 40 -> 5 mm) fitted only to kept faces, smoothed over the
   Meshy surface (80 Laplacian passes) so R gets a smooth extension and no lumps. Residual on kept faces: head median 0.64 mm,
   torso 0.81 mm.
3. **Neck.** Meshy's neck is about twice the v3 neck at the joint (equivalent radius 85 vs 47 mm). Around the joint plane
   (from 40 mm below to 70 mm above z = 0.662) the Meshy neck is slimmed radially (scale 0.53-0.55 at the joint, back to ~0.9 at the jaw), the head keeps Meshy above
   z = 0.6665 and the torso below z = 0.6575, and a lofted band (Hermite, 5 rows) joins each to the unchanged neck-cap rim.
   The joint reads as a narrow ring gap between the helmet neck ring and the gorget.
4. **Cut, blend, zip.** Meshy is clipped (level set) 1 mm inside the seam; within 10 mm of the seam (35 mm under the chin) it is
   blended onto the v3 surface, a 0.7 mm deep, 2.4 mm wide groove is carved 2.2 mm from the seam (a plate line), and the cut is
   zipped to the kept boundary with an optimal (min-length) strip. The throat under the chin and the pauldron/cuff transition are
   relaxed (Laplacian) because Meshy folded there.
5. **Clean-up.** Feature-preserving denoise (bilateral normal filtering, sigma_r 0.3, 2 x 10 iterations), collapse decimation of the
   Meshy part (head 82k -> 52k, torso 184k -> 150k tris), then an untangle pass (BVH overlap -> local smoothing / push under kept
   faces / >= 1.2 mm off the arm parts) until 0 pairs.
6. **Materials.** New faces: `Body_Armour_Head` / `Body_Armour_Torso` (2048² `basecolor.jpg`, `metallicRoughness.png`,
   `normal.png`; 2048² keeps the plate lines at ~0.2-0.3 mm/texel). Baked in Cycles from the denoised full-res Meshy patch and its
   4K PBR maps, then remapped per channel to the ORIGINAL atlas in the 2 cm band around the seam (mean and std, non-red texels):
   Meshy's lighting highlights compressed (1-2 % of texels), metallic 0.63 -> ~0.02, roughness floored at the original p25 (0.349),
   normal-map tilt rescaled to the original deviation. Red accents: Mesh_0 has **no emission**, its red is base colour only; v5 does
   the same (Meshy's red lines mapped to linear (0.20, 0.045, 0.040), roughness 0.40). Kept faces keep `Material.001` (atlas).

### Numbers

| | v3 | v5 | budget |
|---|---|---|---|
| Head tris | 47,088 | **71,764** (kept 13,427 incl. 2,176 cap; new 58,337) | <= 75,000 |
| Torso tris | 281,638 | **377,068** (kept 218,596 incl. 5,003 caps; new 158,472) | <= 380,000 |
| Head / torso volume | 0.004149 / 0.044049 m³ | 0.004660 / 0.045611 m³ | |

- **Topology (both parts, Blender and re-imported glTF):** 0 boundary, 0 non-manifold, 0 inconsistent-winding, 0 degenerate edges.
- **Self-intersections:** head 0; torso 1 (a pre-existing pair of original Mesh_0 faces at (0.247, -0.028, 0.504); v3 had 3).
- **Head-torso:** 160 BVH pairs, all faces touching the shared neck-cap rim (v3: 163, same kind); 0 elsewhere.
- **Arms:** new faces vs every arm part: 0 BVH pairs, minimum distance **5.2 mm** (Right_01_Shoulder). Kept original faces keep
  their v3 contact with the cuffs (1,483 / 619 pairs, as v3).
- **Kept faces:** vertices bit-identical to v3 (0.0 m). 127 (head) / 362 (torso) original triangles were split along the seam;
  the new seam vertices lie on the original edges (<= 6e-17 m off the v3 surface), uvs interpolated, so the texture is unchanged.
- **Seam normal jump** (area-weighted face normals on each side):

  | | immediately incident faces (v4 method) | faces within 4 mm | v3 surface at the same points (4 mm) |
  |---|---|---|---|
  | Head | median 1.1° / p90 16.1° | 5.5° / 18.0° | 2.7° / 6.6° |
  | Torso | median 2.6° / p90 53.8° | 13.2° / 42.6° | 5.7° / 19.2° |

  The head meets the target (<= 12° / <= 22°). The torso does not: the seam sits on the lip of the carved 0.7 mm plate groove
  and, on 29 % of its length, the new surface turns more than 22° (17 % of those are original plate edges). It reads as a plate
  line in the renders, not as a crease (`v5_12_cu_chest_seam.png`, `v5_12_cu_back_seam.png`).

- **2 cm seam band, original atlas vs new material** (linear base colour, non-red texels):

  | Part | | Luminance mean / std | Roughness mean / std | Metallic mean | Normal-map dev. |
  |---|---|---|---|---|---|
  | Head | original | 0.0205 / 0.0098 | 0.401 / 0.052 | 0.0004 | 1.0° |
  | | v5 | 0.0207 / 0.0106 | 0.420 / 0.059 | 0.0027 | 1.8° |
  | Torso | original | 0.0189 / 0.0124 | 0.382 / 0.054 | 0.0083 | 1.8° |
  | | v5 | 0.0183 / 0.0119 | 0.405 / 0.055 | 0.0233 | 2.5° |

  Roughness is slightly higher (never glossier: floor = original p25 0.349). Red accent texels: 0.3 % (head), 0.5 % (torso).

### Files
- `Head/Body_Head.gltf/.bin`, `Torso/Body_Torso.gltf/.bin` (POSITION, NORMAL, TEXCOORD_0, TANGENT; two primitives each:
  `Material.001` atlas + `Body_Armour_*`).
- `textures/Body_Armour_{Head,Torso}_{basecolor.jpg, metallicRoughness.png, normal.png}`; the atlas files are byte-identical to v3.
- `Body_Separated_v5.blend` (images packed, standalone). `Body_Separated.blend` (v3) is untouched.
- Backups: v3 `Downloads/.../Body_v3_backup_before_meshy/`, rejected v4 `Downloads/.../Body_v4_meshy_carved_rejected/`.

### Known limitations
- The shoulder/arm junction: between the pauldron rim and the cuff there is a 1-2 cm transition where Meshy's own (differently
  posed) arm was blended away; it is smooth but plain, with a few bumps at the back corners (`v5_12_cu_arm_junction_*`).
- Under the chin the Meshy throat was relaxed to tuck under the mask; it is plain and has small folds there.
- The back of the helmet is a smooth dome with one ridge (single-image generation: Meshy guessed the back).
- Torso seam normal jump above target (see above).
- The neck joint is a deliberate ring gap down to the v3 neck radius (cap loops unchanged).

### Pictures (`_inspection/v5_*`)
`v5_10_threequarter_before_after_concept.png`, `v5_11_before_after_{front,back,left,right,top}.png`, `v5_12_cu_*.png` (2x2:
v3/v5, textured/solid), `v5_13_seam_highlight.png`, `v5_00_region_R_*.png`, `v5_00_contact_sheet.png`.

---

# v4 (REJECTED): Meshy armour carved into the faired surface
**Rejected:** the armour was only engraved (grooves <= 3 mm) into the old smooth blob, so it looked like cling film with cracks drawn
on it. Kept here for the record; its files are in `Downloads/.../Body_v4_meshy_carved_rejected/`.


The flat faired patches under the hood and scarf (`rec == 2`) now carry armour generated with Meshy and transplanted onto them.
Original Mesh_0 faces, caps, node names, pivots and file paths are unchanged.

**Models and cost.** Total cost was 71 credits (balance 2,707 -> 2,636; budget was 200). Task log:
`Downloads/Crimson_Shadow_Sentinel_extracted/meshy_body_raw/meshy_calls_log.jsonl`.

| Step | Model | Task id | Credits |
|---|---|---|---|
| Concept, front | Image to Image `gpt-image-2-6-sunburst` | 01a234db-0531-76dc-aee9-2f119a7aafc4 | 12 |
| Concept, back | same model; the front concept is a reference | 01a234dc-1ece-732e-bdc8-308402e7d20d | 12 |
| Concept, left | same model; front and back concepts are references | 01a234dd-1304-770e-9a42-21a6f8f24064 | 12 |
| 3D | Multi-Image to 3D `meshy-7.1` (newest API geometry model), `geometry_resolution: 2k`, `texture_model: meshy-7`, PBR, 4K, `should_remesh: false`, `image_enhancement: false` | 01a234de-39c3-73ae-afbb-5220406d9f11 | 35 |

- The inputs were orthographic bust renders of the cape-less body. The concepts are in `_inspection/meshy_01_concept_*.png`.
- The raw GLB (1,120,450 tris) is in `Downloads/.../meshy_body_raw/mi3d_1.glb`.

**Method**
1. **Align.** Similarity ICP of the Meshy bust onto the original surface, done separately for the head (mask) and the torso
   (original faces near the patch). Then a non-rigid fit: 5-6 rounds of Gaussian-RBF displacement fields, σ 40 -> 8 mm,
   fitted to closest-point pairs.

   | Fit | Rigid RMS / p95 / median | After non-rigid fit RMS / p95 / median |
   |---|---|---|
   | Head (mask) | 3.43 / 7.27 / 1.54 mm | 1.81 / **0.98** / 0.06 mm |
   | Torso (original faces within 6 cm of the patch) | 6.29 / 14.02 / 3.27 mm | 0.43 / **0.92** / 0.10 mm |
   | Arm pads (`*_01_Shoulder`) | - | 5.14 / 12.64 mm. Meshy posed the arms differently; they are not used. |

2. **Why the armour is engraved, not raised.** The static `Cape_Hood` and `Cape_Mantle` undersides sit only about 1 mm above
   the faired surface over 98-100 % of the patch. Meshy's armour stands 6-10 mm proud (p95 13-24 mm), so it cannot be copied
   as-is without intersecting them.
   - The patch was subdivided once (boundary loops untouched).
   - Each vertex samples the signed distance to the fitted Meshy surface. A 1.2 mm median removes spikes; a 5 mm Gaussian
     high-pass removes Meshy's bulk.
   - Only the negative part (panel grooves, plate steps, rings) is kept, at gain 1.6, soft-limited to 3 mm.
   - The offset is exactly 0 within 3 mm of an original seam and ramps in over the next 9 mm. At the neck-cap ring it
     ramps over 20 mm.
   - Outward offsets are capped below the hood/mantle/cloth gap (gap − 0.4 mm; cloth gap − 2.5 mm).
   - Fold-overs (faces flipping against the faired normal) and self-intersections are damped locally.
   - Collapse-decimation keeps a protected 4 mm seam band; 1 original vertex merged by the collapse was restored exactly.
3. **Normals.**
   - Original corners keep their v3 custom normals (max deviation 0.048° head, 0.061° torso, from int16 re-encoding).
   - Patch corners blend from the original corner normal at the seam to the geometric normal over 4 mm.
   - The head/torso neck ring uses a joint normal.
4. **Textures.** Each part was smart-UV unwrapped (2048², ~0.2 mm/texel) and baked in Cycles (selected-to-active, 30 mm
   extrusion) from the fitted Meshy surface:
   - base colour: median 7 px + 1.2 px Gaussian to suppress Meshy's "hammered" dot pattern;
   - roughness and metallic: emission bakes;
   - tangent normal: geometry only. Meshy's own normal map was not used, because its dot pattern looked hammered.
     Outliers over 55° were replaced, tilt was soft-limited to 18°, and the normal fades to 12 % strength at the seam over 30 mm.

   Base colour (in linear), roughness and metallic were then remapped so their mean and std in the 2 cm seam band equal the
   original atlas band (raw Meshy was 3-4× too bright, metallic 0.37-0.40, roughness 0.24-0.31).

| Part | Tris v3 -> v4 (budget) | Transplant tris / area | Seam jump median / p90 v3 -> v4* |
|---|---|---|---|
| Head | 47,088 -> **57,646** (≤ 59,000) | 42,986 / 900.6 cm² | 18.8° / 30.0° -> 18.6° / 30.0° |
| Torso | 281,638 -> **349,780** (≤ 352,000) | 100,791 / 768.6 cm² | 20.0° / 35.0° -> 19.7° / 35.0° |

\* Geometric face-normal jump at seam vertices (area-weighted face-normal average on each side), measured the same way for v3
and v4. It is stricter than the v3 section's method (14.1° / 22.5°). The geometry at the seam is the v3 faired surface. The
shading normals are continuous across the seam by construction.

**Seam band, 2 cm (patch vs original atlas)**

| Part | Lum. linear | Lum. std | Roughness (std) | Metallic | Normal dev. mean |
|---|---|---|---|---|---|
| Head | 0.0211 vs 0.0211 | 0.0144 vs 0.0144 | 0.4135 (0.049) vs 0.4135 (0.049) | 0.0036 vs 0.0010 (band std 0.0072) | 5.0° vs 0.8° |
| Torso | 0.0152 vs 0.0152 | 0.0069 vs 0.0069 | 0.4133 (0.035) vs 0.4133 (0.035) | 0.0010 vs 0.0002 (band std 0.0027) | 4.9° vs 0.8° |

**Verification (v4)**
- **Topology:** watertight, with 0 boundary, non-manifold, inconsistent-winding or degenerate edges in Blender and in the
  exported glTF (welded). Volumes: Head 0.004134 m³, Torso 0.044026 m³.
- **Self-intersections involving transplant faces:** 0. The torso keeps its 3 pre-existing original-face pairs.
- **Original faces:** bit-identical to v3 (0.0 m), so their Mesh_0 fidelity is unchanged. Caps are unchanged. The Mesh_0 hash
  is unchanged (`a3966441…`).
- **Cloth rest pose:** minimum clearance 2.817 mm (Torso) and 5.057 mm (Head), the same as v3, which is ≥ 2.0 mm.
- **Static hood / mantle:** every remaining BVH overlap pair lies on the contact rim where those solids were cut from the body,
  within 2.9 mm of the seam (6.8 mm for Head–Mantle at the neck ring). These pairs exist in v3 too (Head–Hood 241 -> 146 pairs).
  No transplant face crosses them elsewhere.
- **Colliders:** the v4 transplant moves at most 0.83 mm (Head) / 1.59 mm (Torso) outward of v3, and median 0.1-0.2 mm inward.
  So the cover of the `cloth_spec.json` spheres changes by under 2 mm, far below the 6 mm rule. `cloth_spec.json` is unchanged.
- **glTF:** NORMAL, TEXCOORD_0 and TANGENT are exported. All image URIs resolve to `../textures/`, and `byteLength` matches the
  `.bin`. Node names and translations are identical to v3.
- **Files:** `Body_Separated_v4.blend` (57.8 MB, compressed) holds `Body_Head` / `Body_Torso` (v4, with face attribute
  `tp` = 1 on transplanted faces) plus hidden `*_v3` copies. `Body_Separated.blend` is untouched.
- **Backup:** v3 is backed up in `Downloads/Crimson_Shadow_Sentinel_extracted/Body_v3_backup_before_meshy/`.

**Known limitations**
- **Most of the "melted" look is still there.** The big smooth shoulder caps, deltoids and upper chest/back above the original
  plates are *original Mesh_0 surface* (Meshy generated them smooth under the cape) or Arms-owned parts. The rules keep both,
  so only the 1,670 cm² faired region (skull, neck, collar band) was replaced (see `_inspection/meshy_13_seam_highlight.png`).
- **The armour is engraved into the faired shape** (grooves ≤ 3 mm). The silhouette is still the faired dome/neck, because the
  static hood and mantle leave about 1 mm of room. To get real raised armour, the hood and mantle undersides (Cape assets) would
  have to be rebuilt.
- **Normal maps differ.** The transplant normal map carries plate shading (mean 5° in the seam band, 9-11° overall), against
  0.8° for the original atlas, whose detail is mostly in geometry.
- **Details lost.** No red emissive accents: Meshy's texture did not keep them. Small rivet pits from Meshy show as dimples.
  A faint dot pattern remains at close range.
- **Seam.** The forehead/mask seam keeps v3's irregular rim line, and the seam jump was not improved beyond v3.
- **Lens patches.** The five arm-junction lens patches (torso, 44.5 cm²) keep `Body_Patch_Torso`.

**Pictures (v4)** (`_inspection/meshy_*`):
- `meshy_00_contact_sheet.png`;
- `meshy_10_before_after_threequarter.png`, `meshy_11_before_after_{front,back,left,right,top}.png`;
- `meshy_12_cu_*.png` (2×2: before/after, textured/solid) for head top/back/side, neck front/side, collar, both shoulder tops,
  upper back and the mask/chest/back seams;
- `meshy_13_seam_highlight.png`, `meshy_14_cape_*.png`;
- `meshy_00_before_*`, `meshy_01_concept_*`, `meshy_02_ref_Mesh0_*`.


---

# v3 (stage 1): head and torso rebuilt under the cape (superseded by v5 above; kept faces and caps are unchanged in v5)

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
