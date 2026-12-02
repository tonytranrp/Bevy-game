# Cape: hood, static mantle (stage 1) and runtime cloth mantle (stage 2)

Source: `Mesh_0` from the Meshy "Crimson Shadow Sentinel" model (1,205,606 tris, faces -Y, Left = +X, Z up in Blender).
The hood and cape were one fused surface with the body. This folder holds that cloth layer as two watertight solids.
The hidden body under them is in `../Body/`.

| Part | File | Tris | Original Mesh_0 tris | Reconstructed (underside) | Cap | Runtime |
|---|---|---|---|---|---|---|
| Hood | `Hood/Cape_Hood.gltf` | 112,426 | 78,972 | 31,815 (820 cm²) | 1,639 | rigid, follows `Body_Head` |
| Mantle | `Mantle/Cape_Mantle.gltf` | 283,812 | 239,486 (incl. 4 fill) | 42,687 (947 cm²) | 1,639 | **static fallback; runtime uses Cape/Cloth** |
| Mantle_Cloth | `Cloth/Cape_Mantle_Cloth.gltf` | 7,884 (rounds 2-4) | - (retopology) | - | - | simulated, pinned to `Body_Torso` (see `Cloth/cloth_spec.json`) |

# Stage 2: the runtime cloth (`Cloth/`)

`Cloth/Cape_Mantle_Cloth.gltf + .bin` is one single-layer, simulation-ready sheet that replaces the static mantle at runtime.
`Cloth/cloth_spec.json` is the machine-readable contract for the stage-3 Bevy `ClothPlugin` (units, coordinate system, pinned
particles, seam welds, colliders, recommended XPBD parameters, render flags and the Blender validation numbers).
Textures: `textures/Cape_Cloth_basecolor.png` (alpha = cut-out mask), `Cape_Cloth_normal.png` (tangent space, OpenGL +Y),
`Cape_Cloth_metallicRoughness.png` (G = roughness, B = metallic), all 2048².

## Round 6 (v7 refit) - current state

The hood, static mantle and cloth rest pose were refit to the v7 body (procedural neck rings, stepped collar, Meshy pauldrons).
Only POSITION / NORMAL (and the cloth TANGENT) bytes and POSITION min/max changed; index buffers, UVs, COLOR_0 pin weights, node names,
pivots and file paths are unchanged. **Cloth runtime contract vs round 3: verified byte-identical** (4,276 vertices, vertex order, indices,
TEXCOORD_0, COLOR_0, seam_weld_groups, nodes, materials). `cloth_spec.json` is now **version 5** (colliders changed).
Backup before this round: `Downloads\Crimson_Shadow_Sentinel_extracted\Cape_v6_backup_before_r6\`. Blender copy: `Cape_Separated_v7.blend`.
**Meshy:** no cape call (the 21 round-6 calls were for the body armour, see `../Body/README.md`).

### Method
- **Hood / mantle:** grid-blurred growth field (v3 body -> v7 body) applied to the round-3 cape, then the v5 layer-preserving push limited
  to points that were outside the body in round 3, then a BVH untangle with long-edge exclusion.
- **Cloth:** v5 rest pose + the neck ring carried with the refit hood (45 mm falloff) + 300 Jacobi edge-length relaxation iterations toward
  the round-3 lengths with a >= 2.9 mm clearance re-push every 20 iterations.
- **Colliders:** spheres moved with the armour (radius capped for >= 3.6 mm rest clearance); the 4 v5 torso hulls were replaced by
  **24 hulls**: CoACD decomposition of the v7 torso, greedy merge while each merged hull stays within 5.5 mm of the real armour (torso + head
  + shoulder / upper-arm parts, sampled where the cloth can reach), <= 32 planes, trimmed for 2.1 mm rest clearance. 68 colliders in total
  (round 5 tried 415 CoACD hulls).

### Targets (failures first)

| | round 3 / limit | v5 cape on v7 body | **v7 refit** | |
|---|---|---|---|---|
| Hood self-intersection pairs | 0 | 983 | **291** | **fails** |
| Hood-mantle pairs | <= 766 | 2,229 | **2,713** | **fails** |
| Mantle volume vs round 3 | ±3 % | - | **-6.4 %** | **fails** (hood +2.3 %, pass) |
| Silhouette IoU vs round 3, hood front-back / sides | >= 0.95 | - | **0.885 / 0.919** | **fails** (mantle 0.951 / 0.963, pass) |
| Cloth rest edge-length change vs round 3, p99 / max | <= 1 % / 3 % | - | **3.02 % / 16.1 %** | **fails** |
| Cloth rest clearance to the body, vertices / 15 samples per triangle | >= 2.6 mm | - | 2.90 mm / **1.64 mm (28 samples below)** | **samples fail** |
| Arms test stretch p99 / max | <= 2.34 % / 29.9 % | - | **2.86 % / 39.9 %** | **fails** |
| Body penetration p99 per region (motion, Torso_back_lower) | <= 3 mm | - | **3.52 mm** (max 3.75) | **fails** (round 4: 3.4 mm, same region, original torso) |
| Mantle self-intersection pairs | <= 989 (0 in neck) | 2,710 | 711 | pass (neck count not measured separately) |
| Hood-head / mantle-head / mantle-torso pairs | <= 364 / 210 / 1,130 | 679 / 271 / 3,207 | 76 / 76 / 136 | pass |
| Cloth move from round 3, max | <= 30 mm | - | 8.4 mm | pass |
| Hull surface outside the armour (cloth-reachable), max | <= 6 mm, few hulls | - | 5.44 mm, 24 hulls | pass |
| Settle / motion stretch p99 | <= 1.53 % / 2.12 % | - | 1.18 % / 1.87 % | pass |
| Settle / motion stretch max | <= 23.0 % / 23.7 % | - | 20.6 % / 20.6 % | pass |
| Body penetration max, all tests | <= 6 mm | - | 0 / 3.75 / 1.59 mm | pass |
| Cloth self-intersections per frame, max | <= 5 | - | 1 / 1 / 5 | pass |

Pictures: `_inspection/v7_cape_{front,back,tq,side,throat,neck_back,shoulder_L,shoulder_R}_r3_vs_v7.png` (round-3 cape vs the refit, both on
the v7 body; the round-3 cape is pierced by the new pauldrons and collar).

## Round 5 (v6 fix-up)

**Result: the cape files are unchanged from round 4 (v5).** Hood, mantle and cloth positions, `cloth_spec.json` (version 4, 48 colliders)
and every glTF / .bin are byte-identical to `Downloads\Crimson_Shadow_Sentinel_extracted\Cape_v5_backup_before_fixup\` (173 files, hash-verified).
Every round-5 cape method that was tried did worse than v5 on at least one hard target, so none was exported. No `Cape_Separated_v6.blend`
was written, because nothing changed. **Meshy:** no API call (0 credits).

### What was tried (all in the scratchpad, not exported)

1. **One shared smooth field from the round-3 cape.** Hood, mantle and cloth move together, in small steps, with a Gaussian-smoothed displacement grid.

   | Variant (sigma) | Hood self | Mantle self | Hood–mantle | Hood–head | Mantle–head | Mantle–torso | Volume hood / mantle | IoU hood f-b / sides |
   |---|---|---|---|---|---|---|---|---|
   | v5 (kept) | 983 | 2,710 | 2,229 | 410 | 347 | 1,130 | -11 % / -10 % | 0.950 / 0.956 |
   | k-NN field, 20 mm | 790 | 1,038 | 2,385 | 76 | 67 | 614 | +3.5 % / -10.7 % | 0.884 / 0.903 |
   | grid field, 25 mm | 671 | 1,285 | 3,410 | 77 | 68 | 373 | +3.5 % / -7.4 % | not measured |
   | grid field, 40 mm | 755 | 1,305 | 3,247 | 74 | 60 | 278 | +2.7 % / -1.2 % | 0.819 / 0.867 |

   The hood self-intersections stay in the neck scarf (z 0.69 m, x ±0.05-0.095 m). There, 59 hood triangles flipped, so the stepped field
   still folds locally. Hood–mantle got worse and the silhouette IoU fell below 0.95. The throat shards (D1) look about the same: `scratchpad/v6/comp/cape_throat_v5_vs_6c.png`.
2. **Cloth on the moved hood:** the v5 stage-2 push gave edge p99 7.8 % and max 24.7 %. A PBD pass (edge lengths + vertex/sample clearance) diverged to p99 10 %.
3. **CoACD pauldron/collar hulls** (D9): 415 convex hulls, max 4.91 mm outside the real armour. In the cloth tests they broke the simulation
   (stretch max 313 % / 430 %, body penetration 18.9 / 28.1 mm, self-intersections up to 5,759), so they were rejected.

### Round-4 cape on the v6 body

The v6 body changed only near the armour seams. Checked against it:

| | v5 body | v6 body | target |
|---|---|---|---|
| Cloth vertex clearance min | 2.72 mm | 2.73 mm (0 vertices < 2.6 mm) | >= 2.6 mm |
| Cloth samples < 2.6 mm (min) | 772 (0.91 mm) | 745 (0.91 mm) | 0 |
| Edge change p99 / max | 1.01 / 6.03 % | unchanged | <= 1 / 3 % |
| Hood–head / Mantle–head / Mantle–torso pairs | 410 / 347 / 1,130 | 284 / 306 / 1,299 | <= 364 / 210 / 1,130 |

Cloth tests on the v6 body (round-3 settings, the v4 colliders; tag V6B). The cloth is driven by the same primitive colliders as in round 4, so it moves the same; the body penetration is measured against the v6 meshes:

| Test | Stretch p99 R3 / v5 / v6 | Stretch max R3 / v5 / v6 | Body pen p99 / max, v6 | Primitive pen, v6 | Self max, v6 | Targets |
|---|---|---|---|---|---|---|
| settle | 1.23 / 1.39 / 1.39 % | 18.0 / 21.4 / 21.4 % | 0.4 / 0.4 mm | 0.0 mm | 1 | p99 <= 1.53 %; max <= R3 + 5 pp (ok) |
| motion | 1.82 / 1.59 / 1.59 % | 18.7 / 21.4 / 21.4 % | 3.4 / 3.4 mm | 0.0 mm | 0 | p99 <= 2.12 %; max <= R3 + 5 pp (ok) |
| arms | 2.04 / 3.07 / 3.07 % | 24.9 / 36.0 / 36.0 % | 1.2 / 1.3 mm | 0.3 mm | 5 | p99 <= 2.34 % (fails); max <= R3 + 5 pp (fails) |

Motion test, lower back: 3.4 / 3.4 mm, still over the 3 mm p99 target. That region is original (kept) torso, so v6 did not change it.

### Open (round 5)
- D1 throat shards, hood/mantle self-intersections (983 / 2,710), hood–mantle 2,229, volumes -11 % / -10 %.
- Cloth: 745 samples < 2.6 mm, max edge change 6.0 %, arms-test stretch p99 3.07 %, motion lower back 3.4 mm.
- D9 pauldron hulls: still the v4 hand-built hulls (up to 26.6 mm proud); the CoACD set was rejected.
- Details: `../Body/_inspection/v6_defect_log.md`.


## Body v5 refit (round 4)

The body under the cape became v5 (full-height armour: segmented helmet, neck rings, collar plates, pauldrons, upper chest and
back plates; see `../Body/README.md`). The armour sits further out than v3, so the whole cape layer was moved OUTWARD.
Runtime contract kept: node names, pivots, file paths, UVs, materials and topology of all three parts; for the cloth also the
vertex count (4,276), vertex order, index buffer, TEXCOORD_0, COLOR_0 pin weights and `seam_weld_groups` (hash-checked against
round 3). Only positions (and normals) changed. Backup of round 3: `Downloads\Crimson_Shadow_Sentinel_extracted\Cape_r3_backup_before_body_v5\`.
Blender file: `Cape_Separated_v5.blend` (new copy; `Cape_Separated.blend` untouched).

### Method

- Hood and static mantle: smooth 3D push field. Where the cape is closer than the clearance to the v5 body, the needed push is
  spread with a max-kernel (radius max(20 mm, 4 x push)) and a Gaussian direction field (sigma 15 mm), no plateau.
  Laplacian untangling was tried and rejected (it shrank the cap by up to 143 mm).
- Cloth: start from the round-3 rest pose. Neck-ring vertices that sit on the hood follow the moved hood's outer vertices
  (smooth 45 mm falloff around them); the throat part of the ring hugs the neck as in round 3. Then 8 clearance pushes
  (vertices + 15 samples per triangle, target 2.7 mm) and 300 passes of Jacobi edge-length relaxation that re-push any vertex
  that drops under the clearance. PBD, L-BFGS and a Blender cloth settle were tried and diverged.
- Colliders (`cloth_spec.json` version 4, 48 colliders): the round-3 spheres are moved by the local armour offset (median over
  each sphere's contact zone) with the radius capped for 3.6 mm rest clearance; the 24 arm hulls are unchanged; 4 new convex
  hulls cover the new armour (32-plane k-means on hull facet normals, HalfspaceIntersection, planes trimmed for 2.1 mm rest clearance).

### Hood and static mantle

| | Hood | Mantle |
|---|---|---|
| Push max / p95 | 27.4 / 16.3 mm | 28.6 / 14.4 mm |
| Silhouette IoU vs round 3 (front-back / sides) | 0.9495 / 0.9562 | 0.9999 / 0.9952 |
| Volume round 3 -> v5 (m³) | 0.004287 -> 0.003827 (-11 %) | 0.009725 -> 0.008747 (-10 %) |
| Tris / verts | 112,426 / 45,758 (unchanged) | 283,812 / 142,298 (unchanged) |

Triangle-pair intersections (round 3 -> v5):

| Pair | Round 3 | v5 |
|---|---|---|
| Hood self | 0 | 983 |
| Mantle self | 989 | 2,710 |
| Hood-Mantle | 766 | 2,229 |
| Hood-Head | 364 | 410 |
| Mantle-Head | 210 | 347 |
| Mantle-Torso | 4,442 | 1,130 |

The new self-intersections sit inside the scarf around the neck; small crinkles show at the throat through the face opening.

### Cloth rest pose

| | Value |
|---|---|
| Vertex clearance min | 2.72 mm (0 vertices under 2.6 mm) |
| Sample clearance min (15 per triangle, ~118k) | 0.91 mm (772 samples under 2.6 mm) |
| Neck-ring vertices on the hood | 1.60-1.77 mm off the hood |
| Edge length change vs round 3, p95 / p99 / max | 0.24 % / 1.01 % / 6.03 % |
| Move from round 3, p95 / max | 0.44 / 8.4 mm |

### Colliders

| Collider | Change |
|---|---|
| Spheres (20) | centres moved <= 2.9 mm; `head_c26` radius 0.05 -> 0.0488, `c40` 0.05 -> 0.0494 |
| Arm hulls (24) | unchanged; rest clearance min 2.098 mm |
| `torso_L_pauldron` (new) | 32 planes / 56 verts, 6 trims, bulge past armour max / p95 21.4 / 14.8 mm |
| `torso_R_pauldron` (new) | 32 planes / 60 verts, 0 trims, 26.6 / 24.1 mm |
| `torso_collar_front` (new) | 32 planes / 40 verts, 5 trims, 16.7 / 11.1 mm |
| `torso_collar_back` (new) | 32 planes / 60 verts, 0 trims, 9.3 / 7.1 mm |

Without the pauldron hulls the motion test gave 30 mm penetration, so they were kept.

### Validation, round 3 -> v5 (same 3 tests, round-3 settings, Blender 5.3)

| Test | Stretch p99 | Stretch max | Body pen p99 / max | Self max | Speed max | Free-edge disp | Compress max |
|---|---|---|---|---|---|---|---|
| settle | 1.23 -> 1.39 % | 18.0 -> 21.4 % | 2.6 / 2.8 -> 0.4 / 0.4 mm | 5 -> 1 | 0.40 -> 0.47 m/s | 7.5 -> 6.8 mm | 64.2 -> 64.0 % |
| motion | 1.82 -> 1.59 % | 18.7 -> 21.4 % | 3.7 / 4.0 -> 3.4 / 3.4 mm | 5 -> 0 | 2.02 -> 2.34 m/s | 7.5 -> 5.9 mm | 72.6 -> 67.7 % |
| arms | 2.04 -> 3.07 % | 24.9 -> 36.0 % | 2.0 / 2.4 -> 1.2 / 1.3 mm | 5 -> 5 | 0.52 -> 0.72 m/s | 9.8 -> 9.4 mm | 74.1 -> 73.9 % |

Collider-primitive penetration: 0 in settle and motion, 0.3 mm in arms.

Per region, real mesh (p99 / max mm; "0" = no cloth vertex inside):

| Region | settle R3 | settle v5 | motion R3 | motion v5 | arms R3 | arms v5 | target (p99 <= 3, max <= 6 mm) |
|---|---|---|---|---|---|---|---|
| `Torso_back_lower` | 0.3 / 0.3 | 0 | 3.6 / 4.0 | 3.4 / 3.4 | 0.3 / 0.3 | 0 | **missed** (motion) |
| `Torso_back_upper` | 0 | 0 | 2.6 / 2.7 | 1.3 / 1.3 | 1.0 / 1.0 | 0 | met |
| `Torso_front_upper` | 0 | 0.4 / 0.4 | 0.9 / 0.9 | 1.3 / 1.3 | 0.6 / 0.6 | 1.2 / 1.3 | met |
| `Torso_shoulder_lower` | 0 | 0 | 1.4 / 1.4 | 0 | 1.2 / 1.3 | 0 | met |
| `Torso_shoulder_upper` | 2.6 / 2.8 | 0 | 3.3 / 3.7 | 0 | 2.2 / 2.4 | 0 | met |

### Known limitations (round 4)

- Hood and mantle are no longer free of self-intersections (hood 983, mantle 2,710 pairs, in the neck scarf).
- Hood thickness not fully kept: volume -11 %.
- Cloth rest: 772 triangle samples are under 2.6 mm (min 0.91 mm); max edge change 6.0 % (target 3 %).
- Arms test: stretch p99 3.07 % is 0.73 pp over the round-3 + 0.3 pp target; stretch max 36 %.
- `Torso_back_lower` in the motion test is 3.4 / 3.4 mm (target p99 <= 3 mm), slightly better than round 3.

### Round-4 pictures (`_inspection/v5_*`)

`v5_cape_{front,back,side,tq,threequarter_full}_r3_vs_v5.png`, close-ups `v5_cape_cu_{hood_rim,throat,shoulder_L,shoulder_R,back_neck}_r3_vs_v5.png`,
and `v5_cloth_rest_and_worst_frames.png` (rest pose plus the worst frame of each test).

## Round 3 (review fixes)

Round-2 exports are backed up in `Downloads/Crimson_Shadow_Sentinel_extracted/stage2_r2_exports_backup/`. The cloth mesh and glTF are
**unchanged** in round 3. Only these changed:
- the colliders (`cloth_spec.json`);
- the basecolor alpha (`textures/Cape_Cloth_basecolor.png`);
- `Cape_Separated.blend`.

| Fix | Done | Result |
|---|---|---|
| A. Arm clipping with convex-hull colliders | **penetration: yes; 6 mm bulge rule: no** | **24 convex hulls** cover the arm plates the cape can reach: shoulder cuffs, upper-arm plates, the elbow housing with its bolt and hinge, and the upper forearm, on both sides. There are 20 spheres for the torso (19) and head (1). Real-armour penetration on every arm part is now **0 mm in all three tests** (round 2: up to 19.6 mm). Every region meets max ≤ 6 mm. Every arm region meets p99 ≤ 3 mm; two torso cells miss it narrowly (3.6 and 3.3 mm, motion test). Stretch p99 improved in all three tests. **Missed:** 9 of the 24 hulls bulge more than 6 mm past the armour somewhere the cloth touched, up to 10.4 mm (table below). |
| B. Neck slits at azimuth 180 | yes | The slits were holes in the basecolor alpha, missed by the bake next to the hood rim. Through them you could see the back side of the cloth fold behind. 26 neck-band faces (rows ≤ 7) were made opaque, which changed 5,550 texels. Ray-cast pixel count of the cloth's back face, the hood or the body seen through the cloth: 0 at azimuths 0, 45, 90 and 180, at rest and at the worst frame of each test (was 256 px at 180). The remaining counts are listed under FIX B below. |

### FIX A: how the hulls were built
1. **Reach.** For each arm part, take the armour vertices within 30 mm of any cloth position seen in the validation runs. Positions
   are expressed in the arm's own rest frame, so they follow the arm.
2. **Decompose.** Split recursively with planes while the exact convex hull bulges more than 3.5 mm past the real armour where the
   cloth reaches (at most 4 pieces per part). Concave parts end up as 2-4 pieces: `L_cuff_0..2`, `L_upperarm_0..3`, `L_elbow_0..3`,
   `L_forearm_0..2`, `R_upperarm_0..3`, `R_elbow_0..3`. `R_cuff` and `R_forearm` are single hulls.
3. **Hull.** Take the exact convex hull and offset it outward by **1.5 mm**.
4. **Reduce.** Cluster the facet normals (spherical k-means, 128) and place each plane at the support of the reachable armour plus
   1.5 mm. Then greedily drop the plane whose removal pokes the polytope least outside the offset exact hull, down to **≤ 32 planes
   and ≤ 64 vertices** (all hulls: 30-32 planes, 56-60 vertices).
5. **Rest clearance.** Wherever a rest cloth vertex was closer than 2.1 mm, move the least-penetrated plane inward instead. This
   happened on 8 hulls; the armour then pokes out of those hulls by ≤ 3.3 mm, inside the collision margin. Result: 0 rest cloth
   vertices inside any collider, with the closest at 2.1 mm.

**Convention in `cloth_spec.json` (also in its `notes`):**
- `{"shape": "convex", "follows": "<part node>", "planes": [[nx, ny, nz, d], ...], "vertices": [...], "faces": [...]}`.
- `planes` and `vertices` are in the followed part's **local glTF space (Y-up)**: world glTF position minus the part node's
  translation. The arm and torso nodes carry translation only.
- Normals are unit length and point outward. A point is inside when `n·p <= d` for every plane.
- Push-out: move the particle along the normal of the least-penetrating plane (largest `n·p - d`) to `n·p = d + margin`.
- `vertices` and `faces` are for debug drawing only.
- Spheres keep the round-2 convention: rest-pose world `center`.

### FIX A: validation (Blender 5.3)
The hulls are real Collision meshes: their closed triangle meshes, parented to the arm empties, with cloth friction 1. The spheres
are UV spheres with friction 5, as in round 2. Cloth settings are unchanged from round 2. Penetration is measured against the
**real** meshes every 2nd frame. Round 2 = R2i2 runs, round 3 = R3f runs.

| Test | Metric | Round 2 (31 spheres) | Round 3 (20 spheres + 24 hulls) |
|---|---|---|---|
| settle 120 f | armour penetration p99 / max | 4.2 / 4.8 mm | **2.6 / 2.8 mm** |
| | stretch p99 / max | 1.55 % / 19.3 % | **1.23 %** / 18.0 % |
| | self-intersections max / mean | 2 / 0.03 | 5 / 0.14 |
| | settled displacement mean (free) | 6.7 mm | 7.5 mm |
| motion 150 f | armour penetration p99 / max | 13.4 / 17.5 mm | **3.7 / 4.0 mm** (torso only; arms 0) |
| | stretch p99 / max | 1.91 % / 21.9 % | **1.82 %** / 18.7 % |
| | self-intersections max / mean | 2 / 0.74 | 5 / 0.11 |
| arms 170 f | armour penetration p99 / max | 14.1 / 19.6 mm | **2.0 / 2.4 mm** (torso only; arms 0) |
| | stretch p99 / max | 2.45 % / 18.2 % | **2.04 %** / 24.9 % |
| | self-intersections max / mean | 7 / 0.50 | 5 / 0.35 |
| all | penetration into the colliders themselves | 0 | 0 |

Stretch p99 is better than round 2 in every test (the limit was "no more than 0.3 % worse"). Self-intersections peak at 5 in every
test, against 2 / 2 / 7 in round 2. The means are lower in motion and arms and slightly higher in settle (0.14 against 0.03), so
there is no spike.

#### Per region, round 2 vs round 3 (p99 / max mm; "0" = no cloth vertex inside that mesh)
| Region (real mesh) | settle R2 | settle R3 | motion R2 | motion R3 | arms R2 | arms R3 | R3 target (p99 ≤ 3, max ≤ 6 mm) |
|---|---|---|---|---|---|---|---|
| `Left_01_Shoulder` | 1.8 / 1.8 | 0 | 4.3 / 4.6 | 0 | 3.7 / 3.7 | 0 | met |
| `Left_02_UpperArm` | 2.1 / 2.1 | 0 | 15.1 / 17.5 | 0 | 17.6 / 19.6 | 0 | met |
| `Left_03_Elbow` | 0 | 0 | 0.7 / 0.7 | 0 | 6.6 / 6.9 | 0 | met |
| `Left_04_Forearm` | 0 | 0 | 3.7 / 3.7 | 0 | 11.9 / 12.1 | 0 | met |
| `Left_Elbow_Bolt_Outer` | 1.3 / 1.4 | 0 | 2.3 / 2.4 | 0 | 3.2 / 3.6 | 0 | met |
| `Left_Elbow_Hinge_Front` | 0 | 0 | 0 | 0 | 6.3 / 6.7 | 0 | met |
| `Right_01_Shoulder` | 0 | 0 | 9.5 / 11.0 | 0 | 0 | 0 | met |
| `Right_02_UpperArm` | 2.6 / 2.6 | 0 | 13.4 / 16.5 | 0 | 12.7 / 14.8 | 0 | met |
| `Right_03_Elbow` | 3.8 / 3.9 | 0 | 8.2 / 9.4 | 0 | 9.8 / 10.2 | 0 | met |
| `Right_04_Forearm` | 1.4 / 1.4 | 0 | 1.1 / 1.1 | 0 | 11.1 / 12.2 | 0 | met |
| `Right_Elbow_Bolt_Outer` | 4.3 / 4.8 | 0 | 4.5 / 4.8 | 0 | 4.8 / 5.2 | 0 | met |
| `Right_Elbow_Hinge_Front` | 0 | 0 | 4.5 / 4.6 | 0 | 5.1 / 5.5 | 0 | met |
| `Torso_back_lower` | 2.2 / 2.3 | 0.3 / 0.3 | 7.1 / 9.1 | 3.6 / 4.0 | 3.8 / 3.9 | 0.3 / 0.3 | **missed** |
| `Torso_back_upper` | 0 | 0 | 3.1 / 3.5 | 2.6 / 2.7 | 1.9 / 2.0 | 1.0 / 1.0 | met |
| `Torso_front_upper` | 0 | 0 | 7.9 / 8.6 | 0.9 / 0.9 | 7.8 / 7.9 | 0.6 / 0.6 | met |
| `Torso_shoulder_lower` | 0 | 0 | 2.3 / 2.3 | 1.4 / 1.4 | 2.3 / 2.3 | 1.2 / 1.3 | met |
| `Torso_shoulder_upper` | 2.1 / 2.1 | 2.6 / 2.8 | 2.0 / 2.0 | 3.3 / 3.7 | 1.6 / 1.6 | 2.2 / 2.4 | **missed** |

The arm targets (p99 ≤ 3 mm, max ≤ 6 mm against the real arm meshes) are met in every arm region and every test. Two torso cells
miss p99 ≤ 3 mm in the motion test:
- `Torso_back_lower`: 3.6 / 4.0 mm (round 2: 7.1 / 9.1 mm);
- `Torso_shoulder_upper`: 3.3 / 3.7 mm.

#### Per hull: sampled bulge past the real armour
"Where the cloth touched" means hull surface samples within 5 mm of a cloth position in the round-3 runs. The reach zone is within
20 mm of any cloth position in rounds 2 and 3.

| Hull | Follows | Planes / verts | Bulge where the cloth touched: max / p95 (mm) | Share of touched samples > 6 mm | Bulge, whole reach zone max (mm) | 6 mm rule |
|---|---|---|---|---|---|---|
| `L_cuff_0` | Left_01_Shoulder | 32 / 60 | 5.3 / 4.0 | 0.0 % | 6.8 | met |
| `L_cuff_1` | Left_01_Shoulder | 31 / 58 | 5.3 / 3.7 | 0.0 % | 7.5 | met |
| `L_cuff_2` | Left_01_Shoulder | 32 / 60 | 2.1 / 2.1 | 0.0 % | 2.6 | met |
| `L_upperarm_0` | Left_02_UpperArm | 31 / 58 | 8.9 / 6.7 | 11.1 % | 8.9 | **missed** |
| `L_upperarm_1` | Left_02_UpperArm | 32 / 60 | 5.2 / 3.7 | 0.0 % | 5.7 | met |
| `L_upperarm_2` | Left_02_UpperArm | 32 / 60 | 2.5 / 2.3 | 0.0 % | 4.6 | met |
| `L_upperarm_3` | Left_02_UpperArm | 32 / 60 | 6.0 / 5.2 | 0.1 % | 6.0 | **missed** |
| `L_elbow_0` | Left_03_Elbow | 32 / 60 | 5.5 / 3.2 | 0.0 % | 9.3 | met |
| `L_elbow_1` | Left_03_Elbow | 32 / 60 | 6.9 / 6.0 | 5.3 % | 8.4 | **missed** |
| `L_elbow_2` | Left_03_Elbow | 32 / 60 | 7.8 / 7.1 | 16.2 % | 7.8 | **missed** |
| `L_elbow_3` | Left_03_Elbow | 32 / 60 | 3.3 / 2.7 | 0.0 % | 5.2 | met |
| `L_forearm_0` | Left_04_Forearm | 32 / 60 | 4.5 / 2.6 | 0.0 % | 6.6 | met |
| `L_forearm_1` | Left_04_Forearm | 32 / 60 | 4.9 / 3.5 | 0.0 % | 4.9 | met |
| `L_forearm_2` | Left_04_Forearm | 32 / 60 | 4.6 / 3.4 | 0.0 % | 5.1 | met |
| `R_cuff` | Right_01_Shoulder | 32 / 60 | 9.0 / 6.9 | 11.2 % | 9.0 | **missed** |
| `R_upperarm_0` | Right_02_UpperArm | 32 / 60 | 5.3 / 4.1 | 0.0 % | 6.6 | met |
| `R_upperarm_1` | Right_02_UpperArm | 32 / 60 | 5.7 / 4.5 | 0.0 % | 6.8 | met |
| `R_upperarm_2` | Right_02_UpperArm | 32 / 60 | 3.7 / 2.8 | 0.0 % | 6.6 | met |
| `R_upperarm_3` | Right_02_UpperArm | 30 / 56 | 5.0 / 4.3 | 0.0 % | 5.0 | met |
| `R_elbow_0` | Right_03_Elbow | 31 / 58 | 7.3 / 4.5 | 1.2 % | 9.7 | **missed** |
| `R_elbow_1` | Right_03_Elbow | 32 / 60 | 6.5 / 5.3 | 2.1 % | 9.9 | **missed** |
| `R_elbow_2` | Right_03_Elbow | 32 / 60 | 10.4 / 8.7 | 33.7 % | 10.6 | **missed** |
| `R_elbow_3` | Right_03_Elbow | 32 / 60 | 5.0 / 4.1 | 0.0 % | 8.0 | met |
| `R_forearm` | Right_04_Forearm | 32 / 60 | 8.3 / 6.7 | 9.6 % | 8.3 | **missed** |

**Bulge rule missed** on 9 hulls (one of them, `L_upperarm_3`, only by rounding at 6.0 mm):
- the right elbow assembly, `R_elbow_2`: 10.4 mm, on 34 % of its touched samples;
- `R_cuff`: 9.0 mm;
- `L_upperarm_0`: 8.9 mm;
- `R_forearm`: 8.3 mm;
- `L_elbow_2`: 7.8 mm;
- `R_elbow_0`: 7.3 mm;
- `L_elbow_1`: 6.9 mm;
- `R_elbow_1`: 6.5 mm.

`_inspection/cloth_r3_hull_bulge_worst.png` shows where. The bulges sit on concave plate junctions:
- the gap between the elbow cop and the bolt housing;
- the top rim of the right cuff;
- the back ridge of the left upper-arm plate.

A convex piece cannot follow these without more pieces. Splitting deeper (up to 8 pieces per elbow) only brought the worst elbow
piece to 7-9 mm and multiplied the internal creases between pieces. Over a bulge, the cloth floats up to that far off the plate.
That is visible only in close-ups of the elbow.

**What was tried:**
- First hull set: arm penetration ≤ 1.9 mm in every test, but the arms test had stretch p99 6.3 % and a 144 % spike. The cloth
  snagged on the hull edges with Blender's cloth friction of 5.
- Cloth friction 1 on the hulls: stretch p99 2.9-4.5 % over three runs. Friction 0.3 was worse (6.4 %).
- Hull-shaped colliders for the lower back and the upper chest made it worse: 21-27 mm penetration and 24 mm sag. Dropped.
- The final set uses 4 + 3 contact-driven torso spheres instead. Front-upper went from 7.9 / 8.6 mm to 0.9 mm, and lower back from
  7.1 / 9.1 mm to 3.6 / 4.0 mm.

**Analysis bug found and fixed in round 3.** The sim logs wrote the arms' rest transform without the 2 cm rig offset in y. Everything
that maps cloth positions into the arm frame was off by 2 cm:
- the round-2 arm-sphere placement (`colliders3.py`);
- the first hull reach clouds;
- the arm pose in all round-2 sim renders (and round 1, which used the same code), where the arms were drawn 2 cm too far back.

The measured penetration numbers were **not** affected, because Blender measures in its own transforms. All `simtf_*.json` files are
corrected; the originals are in the scratch folder. The final hulls were rebuilt with the corrected clouds, and that is what fixed
the arms-test stretch: 2.04 % against 2.9-4.5 % before. The round-2 column of `cloth_r3_clipping_before_after.png` is re-rendered
with the corrected transform. The round-2 clipping is still clearly visible there.

### FIX B: neck slits
- **Cause.** A ray-cast classifier sends 300×300 rays per view through the alpha mask. It showed that every dark slit at azimuth 180
  is the cloth's *back* face seen through alpha holes in the neck band (faces in rows 3-6 next to the hood rim). These are bake
  misses where the high-poly mantle stops under the hood. With the alpha ignored, there are 0 back-face pixels.
- **Fix.** The UV triangles of the 26 neck-band faces (rows ≤ 7) that caused them were filled opaque, dilated by 2 texels. Their
  colour and normal texels were already filled with the nearest cloth colour by the round-2 post-process.
- **Ray-cast counts after the fix** (pixels showing the cloth back face, the hood or the body through the cloth), at rest and at
  settle f21, motion f101 and arms f126:
  - azimuths 0, 45, 90 and 180: **0**;
  - azimuth 135: 0-5 back px, plus 35-55 px of torso through `1798` and `1356`. These are two torn holes in the drape (rows 9-13)
    that are part of the mantle design, not the hood rim or neck ring;
  - azimuths 225, 270 and 315 (front, from below): the throat view accepted in round 2 (front neck-ring faces seen from below)
    plus the front tear `1085`.
- Pictures:
  - `_inspection/cloth_r3_neck_az180_before_after.png`;
  - `_inspection/cloth_r3_neck_8views_rest_and_worst_frames.png`: rest, settle f21, motion f101, arms f126.

### Round-3 pictures (`_inspection/cloth_r3_*`)
- `cloth_r3_00_contact_sheet.png`: overview.
- `cloth_r3_hulls.png`: hulls (orange) and spheres (green) on the body.
- `cloth_r3_clipping_closeups_worst_frames.png`: same frames and cameras as `cloth_r2_clipping_closeups_worst_frames.png`.
- `cloth_r3_clipping_before_after.png`: round 2 against round 3.
- `cloth_r3_hull_bulge_worst.png`: where the worst hulls bulge.
- `cloth_r3_neck_az180_before_after.png`, `cloth_r3_neck_8views_rest_and_worst_frames.png`.
- `cloth_r3_settle_pbr.png`, `cloth_r3_motion_pbr.png`, `cloth_r3_arms_pbr.png`.

## Round 2 (review fixes)

What changed since round 1 (round-1 exports are backed up in
`Downloads/Crimson_Shadow_Sentinel_extracted/stage2_r1_exports_backup/Cape/`):

| Fix | Done | Result |
|---|---|---|
| 1. Armour clipping | partly | 14 fitted primitives were replaced by **31 contact-driven spheres**. Each was placed where the simulated cloth actually touched or entered the armour in earlier runs, with bulge past the real surface ≤ 8.0 mm and every rest cloth vertex ≥ 2.3 mm outside every sphere (0 inside). Settle now meets max ≤ 6 mm (4.8 mm) but not p99 ≤ 3 mm (4.2 mm). Motion and arms still clip on the plated upper arms, elbows and forearms: p99 13-14 mm, max 17.5 / 19.6 mm. Per-region table below. |
| 2. Stiff tatter tongues | yes | **154 faces trimmed** (4,253 → 4,184 particles): every face with no visible texel (alpha ≥ 0.5) within 2 texels was peeled from the hem. 0 visible texels lost by construction: only faces whose round-1 alpha had no texel ≥ 0.5 within 2 texels were removed, and the maps were re-baked on the trimmed mesh's UVs. 41 narrow torn strips (176 faces, ≤ ~4 faces wide) get soft bending: vertex group `bend` / `cloth_spec.json` → `bend_scale`, scale 1 → 0.1 towards the tips, 308 particles. The strips now hang and swing; see `_inspection/cloth_r2_tatters_before_after_side.png`. |
| 3. Hood/neck notches | partly | The neck ring (row 0, 130 vertices, pin 1) was moved onto the hood exterior 4-9 mm above the hood rim, 0.2-1.6 mm off the hood, with 0 triangle intersections against Hood, Head and Torso. The two round-1 back notches are closed, and the back and sides show no gap in the 8-view renders at rest and at the worst frame of each test. **Not met:** from slightly below the front (azimuth 225-315°), the throat under the chin still shows the neck armour between the hood fangs and the cloth's top edge, and 2-3 small dark slits remain at the right side of the hood rim (azimuth 180°). |
| 4. Body holes (Task C) | **no** | See `../Body/README.md` (attempt E: 2 non-manifold edges, 80 self-intersections, arm overlaps). `Body_Torso` is unchanged. |
| 5. Stretch | partly | Stretch p99: 1.55 % settle, 1.91 % motion, **2.45 % arms** (target ≤ 2 %). The 17-22 % max is one rest-shape crease on the left shoulder-back, explained below. |

### Validation, before (round 1) and after (round 2)
Same three tests, Blender 5.3, 30 fps, background runs.

Round-2 settings: quality 25, mass 0.15, tension/compression 600, shear 200, air damping 3, spring damping 25.
- Bending: 80 (ANGULAR), lowered towards 8 on the tatter strips through vertex group `bend`.
- Pins: group `pin`, pin stiffness 15.
- Collisions: distance 1.5 mm, collider thickness 0.5 mm, self-collision 2 mm.
- Colliders: the 31 spheres.

Penetration is the depth of cloth vertices inside the **real** `Body_Torso`, `Body_Head`, `Cape_Hood` and arm meshes, measured
every 2nd frame (those meshes are not colliders in these runs). p99 is taken over all inside vertex samples.

| Test | Metric | Round 1 (14 fitted primitives) | Round 2 (31 spheres) |
|---|---|---|---|
| settle 120 f | armour penetration max | 17.9 mm (39 verts) | **4.8 mm** (p99 4.2, ≤ 17 verts) |
| | stretch max / p99 | 14.7 % / 1.0 % | 19.3 % / 1.55 % |
| | self-intersections max | 0 | 2 |
| | settled displacement mean (free) | 6.8 mm | 6.7 mm |
| motion 150 f | armour penetration max | 29.9 mm (159 verts) | **17.5 mm** (p99 13.4, ≤ 95 verts) |
| | stretch max / p99 | 14.7 % / 1.5 % | 21.9 % / 1.91 % |
| | max speed | 2.17 m/s | 1.96 m/s |
| | self-intersections max | 0 | 2 |
| arms 170 f | armour penetration max | 28.0 mm (194 verts) | **19.6 mm** (p99 14.1, ≤ 157 verts) |
| | stretch max / p99 | 26.0 % / 2.0 % | 18.2 % / **2.45 %** |
| | self-intersections max | 1 | 7 (transient) |
| all | primitive penetration | 0-1.2 mm | 0 mm |

Collider iterations tried in round 2, as armour penetration p99 / max in mm:

| Iteration | Settle | Motion | Arms | Notes |
|---|---|---|---|---|
| it0 (33 spheres) | 10.5 / 17.1 | 28.7 / 30 | 21.1 / 29 | |
| it1 (30) | 19.6 / 21 | 18.6 / 28.3 | 19.2 / 26 | |
| **it2 (31), adopted** | 4.2 / 4.8 | 13.4 / 17.5 | 14.1 / 19.6 | |
| it3 (33, +1 sphere per upper arm) | 4.7 / 5.6 | 13.1 / 16.6 | 13.8 / 19.3 | motion stretch p99 2.69 % (worse), so not adopted |

A shaped-primitive variant (capsules sized to each plate, with a radial bulge cap) collapsed to tiny radii and was abandoned.

Colliders (all spheres, `cloth_spec.json` → `colliders`, with `fit.region`):

| Group | Count | Follows | Radii (mm) | Bulge max (mm) | Rest cloth clearance min (mm) |
|---|---|---|---|---|---|
| torso | 12 | Body_Torso | 130, 130, 130, 100, 100, 100, 100, 70, 70, 50, 35, 35 | 7.8 | 5.1 |
| head | 1 | Body_Head | 50 | 0.0 | 2.4 |
| L_shoulder / R_shoulder | 2 + 2 | Left/Right_01_Shoulder | 18, 18 / 18, 18 | 7.9 / 8.0 | 6.3 / 34.7 |
| L_upperarm / R_upperarm | 4 + 4 | Left/Right_02_UpperArm | 50, 50, 50, 35 (each) | 7.4 / 7.7 | 10.2 / 2.8 |
| L_forearm / R_forearm | 3 + 3 | Left/Right_04_Forearm | 25, 25, 25 / 35, 35, 25 | 7.3 / 7.2 | 4.9 / 2.3 |

### FIX 1: armour penetration per region (round 2, real meshes)
| Region (real mesh) | settle p99 / max (samples) | motion p99 / max (samples) | arms p99 / max (samples) | target met (p99 ≤ 3, max ≤ 6 mm) |
|---|---|---|---|---|
| `Left_02_UpperArm` | 2.1 / 2.1 (21) | 15.1 / 17.5 (783) | 17.6 / 19.6 (1350) | **no** |
| `Right_02_UpperArm` | 2.6 / 2.6 (34) | 13.4 / 16.5 (1753) | 12.7 / 14.8 (468) | **no** |
| `Right_04_Forearm` | 1.4 / 1.4 (18) | 1.1 / 1.1 (5) | 11.1 / 12.2 (165) | **no** |
| `Left_04_Forearm` | - | 3.7 / 3.7 (3) | 11.9 / 12.1 (96) | **no** |
| `Right_01_Shoulder` | - | 9.5 / 11.0 (265) | - | **no** |
| `Right_03_Elbow` | 3.8 / 3.9 (17) | 8.2 / 9.4 (57) | 9.8 / 10.2 (1326) | **no** |
| `Torso_back_lower` | 2.2 / 2.3 (14) | 7.1 / 9.1 (90) | 3.8 / 3.9 (16) | **no** |
| `Torso_front_upper` | - | 7.9 / 8.6 (25) | 7.8 / 7.9 (30) | **no** |
| `Left_03_Elbow` | - | 0.7 / 0.7 (3) | 6.6 / 6.9 (106) | **no** |
| `Left_Elbow_Hinge_Front` | - | - | 6.3 / 6.7 (16) | **no** |
| `Right_Elbow_Hinge_Front` | - | 4.5 / 4.6 (13) | 5.1 / 5.5 (405) | **no** |
| `Right_Elbow_Bolt_Outer` | 4.3 / 4.8 (218) | 4.5 / 4.8 (97) | 4.8 / 5.2 (606) | **no** |
| `Left_01_Shoulder` | 1.8 / 1.8 (3) | 4.3 / 4.6 (109) | 3.7 / 3.7 (93) | **no** |
| `Left_Elbow_Bolt_Outer` | 1.3 / 1.4 (6) | 2.3 / 2.4 (25) | 3.2 / 3.6 (92) | **no** |
| `Torso_back_upper` | - | 3.1 / 3.5 (115) | 1.9 / 2.0 (15) | **no** |
| `Torso_shoulder_lower` | - | 2.3 / 2.3 (5) | 2.3 / 2.3 (11) | yes |
| `Torso_shoulder_upper` | 2.1 / 2.1 (15) | 2.0 / 2.0 (40) | 1.6 / 1.6 (28) | yes |

Body_Head and Cape_Hood: 0 penetrating samples in all three tests.

**Why the arms miss the target.** The upper arm, elbow and forearm are flat-faceted plates. An inscribed sphere can only follow a
plate to within the 8 mm bulge budget over a small patch. The rest-clearance rule (every rest cloth vertex outside every sphere)
also forbids spheres where the capelet already lies within 2-3 mm of the plate at rest. In the motion and arms tests the free
capelet hem lands on exactly those plates, so a 31-sphere set leaves gaps of about 1-2 cm there. One more iteration
(it3, +2 arm spheres) moved the arm numbers by < 1 mm and made stretch worse.

What would close it in stage 3 (not done here):
- per-plate oriented boxes or convex hulls for `*_02_UpperArm`, `*_03_Elbow` and `*_04_Forearm` (about 6 more primitives);
- or a skinned low-poly collision proxy (≈ 300 triangles) of the arm plates with a 2.5 mm margin.

`_inspection/cloth_r2_clipping_closeups_worst_frames.png` shows the worst frames: the upper-arm plates are visibly through the
capelet hem at motion f111/f136 and arms f131/f111. The torso back and shoulders look clean.

### FIX 5: stretch and the 14.7-26 % max
`_inspection/cloth_r2_stretch_map_left_shoulder_back.png` shows the maximum *stretch* per vertex over the motion test (grey < 2 %).
- Of the vertices that ever exceed 10 %, 15/15 (settle), 26/39 (motion) and 27/41 (arms) lie in one spot on the left
  shoulder-back, Blender (0.22, 0.12-0.16, 0.52-0.60).
- At rest there is a crease wall there: the free (pin 0) back drape folds over the back edge of the left shoulder cuff, with
  4.7-11 mm edges across the fold.
- Under gravity the fold opens, and those few short edges take 17-22 % strain. Only 0.85 % of edge-frames exceed 5 %.
- The other > 10 % vertices are single tatter-tip edges during the jump and arm swing.

A local relaxation of the crease was tried. It would have shortened the minimum edge to 3.2 mm, so it was not adopted and was
not simulated. The stage-3 XPBD solver with long-range attachments (`cloth_spec.json` → `long_range_attachments`) caps this kind of
gravity stretch by construction.

**Throat slivers and pale patches.**
- From below, the cloth's top edge under the chin is a band of flat, pale panels with the neck visible behind them
  (`_inspection/cloth_r2_throat_static_vs_cloth.png`). The static mantle continues smoothly there.
- Cause: a single sheet cannot follow the scarf roll's tucked inner layer, so the top row bridges straight across the throat pocket.
- The pale blue-grey look is most likely the HDRI (interior.exr) reflection on those flat, upward-facing panels and on the
  hood-baked overlap band. The basecolour texture was not checked texel by texel there.
- Not fixed in round 2; see FIX 3.

### Round-2 pictures (`_inspection/cloth_r2_*`)
- `cloth_r2_00_contact_sheet.png`: overview.
- `cloth_r2_01_rest_vs_static_{pbr,solid}.png`, `cloth_r2_03_topology_wireframe.png`, `cloth_r2_04_pin_weights.png`,
  `cloth_r2_05_colliders.png` (31 spheres).
- Test sheets (front, back, side): `cloth_r2_settle_{pbr,solid}.png`, `cloth_r2_motion_{pbr,solid}.png`, `cloth_r2_arms_{pbr,solid}.png`.
- FIX 1: `cloth_r2_clipping_closeups_worst_frames.png`.
- FIX 2: `cloth_r2_tatters_before_after_side.png` (same frames 60/95/123, side view, round 1 vs round 2).
- FIX 3: `cloth_r2_neck_notches_before.png`, `cloth_r2_neck_notches_after.png`, `cloth_r2_neck_8views_rest.png`,
  `cloth_r2_neck_8views_closeup_rest.png`, `cloth_r2_neck_8views_worst_frames.png` (settle f21, motion f101, arms f126).
- FIX 5: `cloth_r2_stretch_map_left_shoulder_back.png`, `cloth_r2_throat_static_vs_cloth.png`.
- The round-1 pictures (`cloth_0*`, `cloth_{settle,motion,arms}_*`, `cloth_1*`) are kept for comparison.

## Mesh
| | Value |
|---|---|
| glTF vertices / triangles | 4,276 / 7,884 (4,184 particles; 92 vertices are UV-seam duplicates, welded via `mesh.seam_weld_groups`) |
| Faces before triangulation | 3,345 quads + 1,194 triangles (quad-dominant; triangles sit where columns are inserted/merged) |
| Edge length (all exported triangle edges) | min 4.58, p1 6.91, median 11.06, p99 17.09, max 21.26 mm |
| Edge uniformity | 99.4 % of edges inside one 3× band [6.5, 19.5] mm; overall max/min 4.3× (50 short edges at push-out zones, 1 long) |
| Minimum triangle angle | 99.96 % of triangles ≥ 20° (p1 33.0°, median 43.9°) |
| Topology | manifold, 0 non-manifold edges, 0 inconsistent-winding edges, no degenerate faces (worst triangle 6.8°; only 2 triangles under 20°) |
| Open boundaries | 2 loops: the hem (354 vertices, 3.76 m, longer after the round-2 tatter trim) and the neck ring (130 vertices, 1.35 m). Torn holes are alpha, not geometry |
| UVs | 3 islands, seams at the front centre (under the scarf) and at 45° / 135° on the back (the 135° one runs inside the right-back pleat); 49.9 % of the square used (~0.66 mm per texel). UV-area / 3D-area ratio (normalised): p1 0.73, p5 0.84, median 0.99, p95 1.21, p99 1.41 |
| Attributes | POSITION, NORMAL, TEXCOORD_0, TANGENT, COLOR_0 (R pin weight, G visible-cloth flag, B normalised drape distance, A = 1) |
| Node | `Cape_Mantle_Cloth`, translation = pivot (0, 0.603, -0.027) glTF (Blender (0, 0.027, 0.603)), like the static mantle |

**Vertex budget (≈4.3 k particles).** The visible sheet is 0.43 m². An 11 mm grid keeps 3-5 samples across the 30-50 mm scarf and
drape folds (smaller wrinkles live in the normal map) and lets the ragged hem be an alpha mask. In stage 3 the CPU cost is about
12.4 k stretch/shear + ~12 k bending constraints × 10 substeps. That is a mid-range budget inside the 2,500-6,000 target
(the LRA paper ran a 1,500-vertex dress in under 1 ms on one core in 2012).

## How it was built (method and why)
1. **Outer envelope.** Rays were cast from outside toward a point inside the neck (0, 0.03, 0.60) on a 0.25° × 0.2° grid
   (785 × 1,440 rays) against mantle + hood + body + arms. The first mantle hit gives the outer surface, so the inner sides of
   free-hanging tails and fold undersides drop out by construction.
2. **Domain.** The mantle hits are kept and joined with a 4 mm band of hood surface above the split plane, which becomes the neck
   overlap. Shallow hood notches are filled (≤ 15 mm). Ragged-tooth gaps narrower than ~7 cm are closed, the result is filled, and
   the domain gets a 12.5 mm geodesic hem margin. The radius field over the margin, the teeth gaps and holes is filled with a
   biharmonic (thin-plate) solve.
3. **Structured retopology.** Rows are level sets of the geodesic drape distance from the neck boundary, measured on the true
   envelope, so the rows also climb fold walls. Columns are propagated down the drape (nearest point on the next row). Columns
   are inserted when a gap exceeds 1.45 h and merged below 0.5 h, with h = 11 mm. The strips are zippered into quads plus a few
   triangles. Edge flow therefore runs down from the neck and shoulders.
   *Why not QuadriFlow/voxel remesh?* QuadriFlow cannot be steered to a drape-aligned field. A voxel remesh closes the thin
   double-sided tails into tubes. Isotropic triangles would lose the quad flow.
4. **Clean-up and quality.** Welds, non-manifold, bow-tie and winding-conflict faces were removed. Short edges were collapsed
   (< 6.6 mm) and long ones split (> 18.5 mm). Triangle pairs were joined into quads. Small artefact holes were filled. An
   accept-only relaxation then ran: tangential smoothing projected onto the envelope, accepted only if the local min angle and
   edge-length quality improve.
5. **Clearance (the stage-1 arm-junction fix).** Every vertex and 15 samples per triangle were pushed to ≥ 2.6 mm outside
   `Body_Torso`, `Body_Head`, `Cape_Hood` and all 14 arm parts near the cape. Inside tests use ray parity and distances are
   exact closest-point. The pushes have a smooth smoothstep falloff (radius max(15 mm, 4 × push)).
   - 658 vertices were lifted > 1 mm, covering 13.8 % of the area (600 cm²). The maximum lift is 20.7 mm.
   - The big lifts are around the hood's front-edge "fangs" that rest on the scarf (15-21 mm), at the three arm-junction stubs
     (14-18 mm) and at the right front tail tip lying on the forearm (14 mm). Everywhere else lifts are 2-6 mm (the neck overlap band and the contact rims).
6. **UV + bake.** The mesh was unwrapped (Blender *Minimum Stretch*) and baked in Cycles with *Selected to Active* from the static
   mantle's original outer surface plus the hood (overlap band). No cage: extrusion 4 mm, max ray 30 mm, margin 16 px EXTEND.
   - Base colour was baked as Diffuse colour only. Normal is tangent space, +X +Y +Z (OpenGL, as glTF requires). Roughness was baked directly; metallic and the alpha mask were baked via Emit.
   - The alpha is the hit/miss of the high-poly along the cloth normal, thresholded, de-speckled and dilated by 1 texel. Colour,
     normal and MR under transparent texels are filled with the nearest opaque texel, so mip-mapping leaves no dark fringe.

## Clearance and fidelity (rest pose)
| Check | Result |
|---|---|
| Triangle intersections (BVH overlap) with `Body_Torso`, `Body_Head`, `Cape_Hood`, 14 arm parts | **0** for every part; cloth self-intersections 0 |
| Min distance, 28 samples per triangle (round 2) | Torso 2.82, Head 5.06, Hood **0.22** (the neck ring now sits on the hood exterior, see round 2), Left_01_Shoulder 2.54, Left_02_UpperArm 3.05, Right_01_Shoulder 7.71, Right_02_UpperArm 4.01 mm, all other arm parts ≥ 3.3 mm |
| Distance to the original outer surface, visible cloth (alpha ≥ 0.5), not lifted | mean **0.85 mm**, p95 3.55, max 15.0 mm; > 8 mm on 1.14 % of the area (50 cm²) |
| Same, lifted for clearance | mean 3.83, p95 9.2, max 18.5 mm (488 cm²) |
| Same, invisible hem extension / teeth-gap fill | mean 7.1, max 22.3 mm (331 cm²) |
| Silhouette IoU vs static mantle (orthographic, 0.8 mm pixels, round 2) | front/back 0.9638, sides 0.9455; **below the hood split plane: 0.9737 / 0.9701**. The difference is the deliberate 4 mm hood overlap band (`_inspection/cloth_12_silhouette_iou.png`) |
| Hood-cloth neck join | Round 2: the neck ring sits on the hood exterior 4-9 mm above the hood rim, 0.2-1.6 mm off it, so the two round-1 back notches are closed. Remaining: the front throat / hood fangs, see round 2 FIX 3 |

## Pinning (COLOR_0.R and vertex group `pin`)
- **Neck ring and the whole front scarf/cowl = 1 (rigid).** The pinned band is 3.5 cm of drape distance at the back and widens to
  20.5 cm at the front centre, so the fused scarf roll stays rigid and cannot tangle.
- **Shoulder tops are partial**, up to 0.45. The weight fades to 0 between 12 and 20 cm of drape distance.
- **The back drape, capelet hems and front tails are free (0).**
- Raised-cosine falloffs plus 6 smoothing passes keep the largest weight step between neighbours at 0.26.
- Counts (round 2): 708 particles at 1, 1,723 partial, 1,753 free; largest neighbour step 0.25.
- Picture: `_inspection/cloth_04_pin_weights.png`.

## Colliders - round 1 (superseded: round 2 used 31 spheres, round 3 uses 20 spheres + 24 convex hulls, see above)
Fitting method (round 1):
- Each collider was least-squares fitted (soft-L1, bounded radius) to the armour surface within 3 cm of the cloth.
- Its radius was then capped so every rest cloth vertex stays ≥ 3.6 mm outside it. That is the 2.5 mm collision margin + 1.1 mm,
  so nothing is pushed at frame 1. Result: 0 cloth vertices inside any collider.

Column meanings:
- *Outside* = how far the real surface pokes out of the primitive.
- *Bulge* = how far the primitive sticks out beyond the real surface, measured radially over the region.

| Collider | Type | Follows | r (mm) | Outside max / p95 (mm) | Bulge max (mm) | Region within 4 mm | Rest cloth clearance (mm) |
|---|---|---|---|---|---|---|---|
| `head` | sphere | Body_Head | 96.8 | 23.3 / 17.3 | 28.3 | 0.60 | 8.6 |
| `hood` | capsule | Body_Head | 106.2 | 89.1 / 67.6 | 22.3 | 0.04 | 3.6 |
| `neck` | capsule | Body_Torso | 41.3 | 93.8 / 73.4 | 3.1 | 0.06 | 3.6 |
| `chest_upper` | capsule | Body_Torso | 127.3 | 34.6 / 16.1 | 21.1 | 0.56 | 3.6 |
| `back_upper` | capsule | Body_Torso | 130.0 | 25.9 / 10.0 | 12.4 | 0.82 | 5.7 |
| `back_lower` | capsule | Body_Torso | 80.2 | 53.3 / 51.9 | 0.0 | 0.00 | 3.6 |
| `shoulder_dome_L` | sphere | Body_Torso | 80.8 | 59.9 / 26.6 | 12.7 | 0.66 | 3.6 |
| `shoulder_dome_R` | sphere | Body_Torso | 90.0 | 62.6 / 24.5 | 25.1 | 0.54 | 4.3 |
| `shoulder_cuff_L` | sphere | Left_01_Shoulder | 70.0 | 16.5 / 10.9 | 21.0 | 0.67 | 6.4 |
| `shoulder_cuff_R` | sphere | Right_01_Shoulder | 70.0 | 17.0 / 10.6 | 16.9 | 0.67 | 10.4 |
| `upper_arm_L` | capsule | Left_02_UpperArm | 60.0 | 25.0 / 12.5 | 22.6 | 0.77 | 6.7 |
| `upper_arm_R` | capsule | Right_02_UpperArm | 60.0 | 26.9 / 17.0 | 17.5 | 0.58 | 5.4 |
| `forearm_L` | capsule | Left_04_Forearm | 17.1 | 18.6 / 14.3 | 16.7 | 0.34 | 3.6 |
| `forearm_R` | capsule | Right_04_Forearm | 10.2 | 37.8 / 30.3 | 10.0 | 0.07 | 3.6 |

The deltoid dome is `Body_Torso` geometry (Arms README), so `shoulder_dome_*` follow the torso and `shoulder_cuff_*` follow
`*_01_Shoulder`. `hood`, `neck`, `back_lower` and `forearm_R` are poor fits: coverage ≤ 0.07 and the armour pokes out by 3.8-9.4 cm.
They act as backstops only. The pinned neck region makes `hood`/`neck` uncritical.

## Blender cloth validation - round 1 (background Blender 5.3, 30 fps; round-2 results are in the round-2 section)
Round-1 settings: quality 25, vertex mass 0.15, air damping 3, tension/compression 600, shear 200, bending 80 (ANGULAR), all spring
damping 25 (bending 1), pin group `pin` with pin stiffness 15, collision distance 2.5 mm (collision quality 6), self-collision on
(2 mm), colliders = the 14 primitives above as Collision meshes (outer thickness 1 mm). Body, hood, arms and the pinned cloth were
moved by one parent empty. The arm chains (01_Shoulder ... 04_Forearm, bolts and hinge) were moved by an empty at the
`*_02_UpperArm` ball centre (`../Arms/manifest.json`). Duplicates were used and the live scene was never touched.

| Test (frames) | Max edge stretch / p99 | Max compression | Penetration of primitives max | Real armour penetration max (verts) | Self-intersections max | Max speed | Settled displacement |
|---|---|---|---|---|---|---|---|
| (a) settle, 120 f | 14.7 % / 1.0 % | 45.8 % | 0 mm | 17.9 mm (39) | 0 | 0.25 m/s | mean 6.8 mm free / 5.6 mm all, p95 18.7, max 97.6 mm (tail tip) |
| (b) motion: yaw ±35°, 0.5 m forward and back, 15 cm jump, 150 f | 14.7 % / 1.5 % | 70 % | 0 mm | 29.9 mm (159) | 0 | 2.17 m/s (no explosion; the rig-driven pinned parts reach ~1.5 m/s) | end: mean 9.8 mm |
| (c) arms 45° forward, then 45° sideways, 170 f | 26.0 % / 2.0 % | 73 % | 1.2 mm | 28.0 mm (194) | 1 | 0.65 m/s | end: mean 10.9 mm |

Comparison with the real body/hood/arm meshes as Blender colliders (collision distance 2.5 mm, thickness 1 mm):
- Real-armour penetration drops to 1.6 / 2.0 / 9.3 mm.
- Blender's collision response against the 280 k-triangle torso and the arm caps then shows local strain: p99 5.9 / 9.9 / 9.6 %,
  max 116-126 %.
- Self-intersections rise to 2 / 11 / 27, and the settled mean displacement is 11 mm.

The primitives are the stable choice for real time. Where they under-cover the armour (tails over the forearms, the lower back,
the arm caps), the cloth can touch the real armour by up to ~3 cm; add primitives there if it shows. Earlier tuning variants
(quality 10-25, tension 60-600, bending 20-80, mass 0.1-0.3) are listed in the stage-2 scratch logs. Bending 80 and mass 0.15
gave the first stable run with no self-intersections.

How Blender's values translate to XPBD is in `cloth_spec.json` → `simulation.xpbd_recommended`. The translation is
**approximate**:
- total mass 0.30 kg; 60 Hz with 10 substeps × 1 iteration;
- stretch compliance 1e-7 m/N, shear 1e-6, bending 2e-3 (opposite-vertex distance constraints);
- long-range attachments to the nearest fully pinned particle (≤ 1.03 × rest geodesic length);
- collision margin 2.5 mm, velocity damping 0.6 /s.

## Stage-3 notes (Bevy 0.20.1, checked in the 0.20.1 crate sources)
- `bevy_gltf` maps `COLOR_0` → `Mesh::ATTRIBUTE_COLOR` (`vertex_attributes.rs`). `StandardMaterial` multiplies base colour by it
  (the `VERTEX_COLORS` shader def is set whenever the mesh has the attribute). **Read the pin weights, then
  `mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR)`** (or overwrite it with white) before rendering, or the cape is tinted by its pin map.
  The alternative is a custom attribute registered with `GltfPlugin::add_custom_vertex_attribute`.
- The glTF material is `doubleSided: true` and `alphaMode: MASK` (cutoff 0.5 by default). Bevy maps these to `double_sided` +
  `cull_mode: None` and `AlphaMode::Mask(0.5)`. `AlphaMode::AlphaToCoverage` also exists and needs MSAA.
- Updating the mesh: keep `RenderAssetUsages::MAIN_WORLD | RENDER_WORLD`. Write positions via `Mesh::attribute_mut` or
  `try_insert_attribute`; `insert_attribute` panics once extracted. Recompute normals each step (`compute_smooth_normals`).
  `Aabb` is recomputed on `AssetChanged<Mesh3d>`; `NoFrustumCulling` is the fallback.
- Weld the 92 seam duplicates into single particles (`mesh.seam_weld_groups`).
- **Crates**: no published cloth crate supports Bevy 0.20 yet. `bevy_silk` 0.10.0 targets Bevy 0.17, `bevy_verlet` 0.10.0 targets
  0.17, and `bevy_softbody` 0.1.0 (GPU XPBD) targets ^0.19. A hand-written CPU XPBD `ClothPlugin` is the right call.

## Research (stage 2)
- XPBD (Macklin, Müller, Chentanez 2016), compliance α̃ = α/Δt² and the λ update: https://matthias-research.github.io/pages/publications/XPBD.pdf , http://mmacklin.com/xpbd.pdf
- Small Steps in Physics Simulation (Macklin et al. 2019), many substeps × 1 iteration: https://mmacklin.com/smallsteps.pdf
- Long Range Attachments (Kim, Chentanez, Müller 2012), tethers to the attachment points of a cape: https://matthias-research.github.io/pages/publications/sca2012cloth.pdf
- Ten Minute Physics #14 cloth (substeps 15, stretch compliance 0, bending as an opposite-vertex distance): https://github.com/matthias-research/pages/blob/master/tenMinutePhysics/14-cloth.html
- Strain Based Dynamics and PBD course notes, triangulation dependence and locking: https://matthias-research.github.io/pages/publications/strainBasedDynamics.pdf , https://matthias-research.github.io/pages/publications/PBDTutorial2017-CourseNotes.pdf , http://animation.rwth-aachen.de/media/papers/2011-VRIPHYS-Locking_Free_Triangle_Meshes.pdf
- Proxy cloth: https://kuiwuchn.github.io/proxycloth/proxycloth.pdf ; MagicaCloth notes: https://discussions.unity.com/t/released-magicacloth2-hybrid-cloth-simulation/908244/233 ; budget thread: https://forums.unrealengine.com/t/how-to-setup-low-budget-chaos-cloth-sim/2701370
- Pin/max-distance painting: Unreal Chaos Cloth https://dev.epicgames.com/documentation/unreal-engine/clothing-tool-properties-reference?application_version=4.27 , UEFN https://dev.epicgames.com/documentation/en-us/fortnite/configure-the-clothing-asset-parameters-in-unreal-editor-for-fortnite , Unity Cloth https://docs.unity3d.com/Manual/class-Cloth.html , NvCloth solver https://raw.githubusercontent.com/NVIDIAGameWorks/NvCloth/master/NvCloth/docs/documentation/Solver/Index.html
- Blender: baking https://docs.blender.org/manual/en/latest/render/cycles/baking.html , cloth https://docs.blender.org/manual/en/latest/physics/cloth/introduction.html , cloth settings API https://docs.blender.org/api/current/bpy.types.ClothSettings.html , cloth collisions https://docs.blender.org/manual/en/latest/physics/cloth/settings/collisions.html , pinning https://docs.blender.org/manual/en/latest/physics/cloth/settings/shape.html , glTF add-on https://docs.blender.org/manual/en/latest/addons/scene_gltf2.html , glTF 2.0 spec https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html
- Anti-aliased alpha test: https://bgolus.medium.com/anti-aliased-alpha-test-the-esoteric-alpha-to-coverage-8b177335ae4f
- Bevy cloth crates: https://crates.io/crates/bevy_silk , https://github.com/ManevilleF/bevy_silk , https://crates.io/crates/bevy_verlet , https://crates.io/crates/bevy_softbody

## Stage-2 shortfalls, round 1 (see the round-2 section for the current list)
1. **Edge strain.** The max edge strain exceeds the 5 % target in every test: 14.7 / 14.7 / 26 %. These are single short edges
   at the left shoulder-back (0.23, 0.12, 0.56) and the push-out zones. The 99th percentile is 1.0-2.0 %.
2. **Edge-length ratio.** The overall max/min ratio is 4.3×; 99.4 % of edges are within 3×.
3. **Layer overlaps.** Where the original mantle overlaps itself, a single sheet cannot follow both layers: the right-back pleat
   (θ 120-150°) and the scarf-roll lip / throat pocket (θ 240-300°, z ≈ 0.64). There the visible cloth deviates by up to
   15 mm (> 8 mm on 50 cm², 1.1 % of the area). The texture shows the overlapped layer.
4. **Silhouette IoU.** The raw IoU is 0.967 front/back and 0.946 sides, against the 0.97 target, because of the deliberate hood
   overlap band. Below the split plane it is 0.973 / 0.970.
5. **Neck join.** Two small hood-fold notches show a gap of up to 14 mm; everything else is overlapped (25 of 2,836 loop points
   visible).
6. **Primitive coverage.** Real-armour penetration in the primitive-collider runs is up to 3 cm.
7. **Task C (body holes).** Not done; see `../Body/README.md`.

## Stage-2 pictures (`_inspection/cloth_*`)
- `cloth_00_contact_sheet.png`: overview.
- `cloth_01_rest_vs_static_{pbr,solid}.png`: cloth vs static mantle from identical cameras (6 views).
- `cloth_03_topology_wireframe.png`, `cloth_04_pin_weights.png`, `cloth_05_colliders.png`.
- `cloth_settle_{pbr,solid}.png` (frames 1/30/60/120), `cloth_motion_{pbr,solid}.png` (yaw ±35°, forward, jump),
  `cloth_arms_{pbr,solid}.png` (45° forward, 45° sideways). Each sheet shows front, back and side.
- `cloth_12_silhouette_iou.png`, `cloth_13_baked_maps_basecolor_normal_alpha_roughness.png`.

# Stage 1 notes (static hood and mantle)

Original faces use the shared Meshy atlas in `textures/`. Reconstructed underside faces (v3) use one constant PBR material per part, with no textures and no normal map. The values are the means of the original atlas over the 2 cm band of the cape's own cloth faces around the underside (contact rim excluded):
- `Cape_Underside_Hood`: base colour (linear) 0.0167 / 0.0168 / 0.0180, roughness 0.486, metallic 0.0002.
- `Cape_Underside_Mantle`: base colour (linear) 0.0188 / 0.0193 / 0.0212, roughness 0.437, metallic 0.0033.

Patch minus band, per channel:

| Part | Version | Luminance | Roughness | Metallic | Normal deviation |
|---|---|---|---|---|---|
| Hood | v3 | +0.0001 | +0.000 | 0.000 | −1.65° (flat) |
| Hood | v2 | +0.0005 | +0.049 | | |
| Mantle | v3 | 0.000 | 0.000 | −0.0002 | −0.92° |
| Mantle | v2 | −0.0014 | +0.091 | | |

The v2 textured patch was rougher and had a 72-px crop normal map.
`Cape_Separated.blend` is standalone: images are packed and it has no links. `manifest.json` uses the Legs schema plus
cloth fields: thickness, clearance, pin regions and `moves_with`. Seam polylines are in `_inspection/cape_seams/*.json`.

## What is what
- **Outer surface** = original Mesh_0 faces. Max vertex deviation is 6.1e-8 m.
- **Fused contact rim (v2/v3)** = a 12-32 mm band (width adaptive: +10 mm wherever a fairing pass measured a body-seam normal jump above 25-30°) of hidden Mesh_0 faces next to the cloth hem crease. Here the cloth
  curls down onto the armour. This band used to sit on the body and showed up as torn ragged lips (the review's
  "collar skirt hem", "head side lip" and "shoulder-back flaps"). The numbers on it show it is not armour surface:
  - normals deviate a median 57-60° at the crease, 36-47° at 2-4 mm and 18-23° at 8-12 mm from the armour 12-25 mm away;
  - exposure median is 0.0 on the torso and 0.05 on the head (98.8 % / 93.9 % of its area has exposure ≤ 0.3);
  - roughness median is 0.42 (torso) and 0.45 (head), between armour 0.36 and cloth 0.50.
  The band now belongs to the cape part as the continuation of its outer surface. Head rim: 4,240 faces, 64.7 cm² (1.1 % of its area has exposure > 0.3).
  Torso rim (collar plus the left-back shoulder hole): 7,838 faces, 102.4 cm² (10.5 % of its area has exposure > 0.3: a few visible armour slivers at the hem edge are now Mantle-owned).
- **Underside** = reconstructed surface `U = B + c·n`. `B` is the rebuilt body and `n` is its smoothed normal.
  `c = min(1.0 mm, 0.03·d + 4·d²)`, where `d` is the geodesic distance from the rim cut. The gap ramps to 0 at the rim
  cut and at the neck ring.
- **Arm-junction contact patches**: 0.8 mm offset copies of the Arms v2 rebuilt patches (unchanged from v1).
- **Hood/Mantle cap**: a planar annulus on the split plane. Both parts share it with opposite normals.

## Splits
- **Hood | Mantle**: an *artificial* plane `z = 0.69 + 0.2·y`. Hood and scarf are one continuous sheet and no plane
  follows a crease (best crease fraction 0.49 over 80 candidate planes). The chosen plane gives the shortest section.
  It stays ≥ 4.6 mm below the face-opening seam and 44 mm above the collar seam, hidden under the scarf folds.
  The section is an annulus: outer loop 1,418 vertices, inner loop 221.
- **No Cowl**: the scarf has no free edge lying on the mantle with its own underside, so there is no evidence for a separate part.
- **Cloth | body** crease seams (`Seam_*` JSON): graph-cut labels, then a per-point valley-bottom search, then an exact
  zero-set cut. 92.3 % of points are on a crease. Distance to the valley: mean 0.071 mm, p95 0.269 mm, max 1.958 mm
  (at the right-shoulder front junction).
- **v2 part cut** (`*_rimcut.json`): the geodesic offset of the crease, 12 mm plus up to 10 mm where the first G1 pass
  failed. It never comes closer than 3 mm to an arm, hip or pouch cap.
  - Face opening: 0.738 m.
  - Collar: 1.105 m.
  - Left-back hole: 0.188 m + 0.059 m.

## Cloth thickness and clearance
- Measured single-layer thickness: median 5.77 mm (min 2.70, max 11.99, n = 61, at hems, the hood rim and torn holes).
- Underside to body clearance (`Body_*` plus arm parts):
  - Hood: median 1.000 mm, max 1.000 mm. 2.1 % of vertices are below 0.3 mm. Away from seams 0.28 % are below 0.3 mm (min 0.165 mm), where the hood underside was allowed closer so the head side stays smooth.
  - Mantle: median 1.000 mm, max 2.97 mm, 0 % above 3 mm. 6.1 % are below 0.3 mm (seam ramps and arm-junction contact lines).

## Verification (v3)
- **Topology**: Hood and Mantle are watertight, with 0 boundary, non-manifold, inconsistent-winding or degenerate edges.
  Volumes: Hood 0.004287 m³, Mantle 0.009725 m³.
- **Real intersecting triangle pairs** (shared-vertex pairs excluded):

  | Pair | v3 | v1 |
  |---|---|---|
  | Hood self | 0 | 16 |
  | Hood–Head | 0 | 11 |
  | Hood–Mantle | 0 | 0 |
  | Mantle self | 1,976 | 2,014 |
  | Mantle–Torso | 389 | 397 |
  | Mantle–arms | 771 | 771 |

  The Mantle clusters are at the arm-junction stubs: (−0.26, 0.05, 0.51), (−0.25, −0.03, 0.49) and (0.25, −0.03, 0.50), plus the right elbow fin.
- **glTF re-import**: triangle counts match, all images load, and the `../textures/` URIs resolve.
- **Material band check (2 cm, 4 channels)**: see the Materials table above. The underside has constant factors, so UV density does not apply.
- **PBR renders**: `cape_9x_pbr_underside_{below,below_back}.png`, `cape_9x_pbr_reassembly_{front_tq,back_tq}.png`.

## Research notes
- Katz & Tal 2003, hierarchical mesh decomposition: https://www.ee.technion.ac.il/~ayellet/Ps/0325_ayt.pdf
- Golovinskiy & Funkhouser 2008, randomized cuts: https://gfx.cs.princeton.edu/pubs/Golovinskiy_2008_RCF/paper.pdf
- CGAL surface mesh segmentation: https://doc.cgal.org/latest/Surface_mesh_segmentation/index.html
- Intelligent scissoring for meshes: http://citeseerx.ist.psu.edu/viewdoc/summary?doi=10.1.1.323.7956
- CloSe (3DV 2024), clothing segmentation: https://doi.org/10.1109/3dv62453.2024.00020
- Liepa 2003, filling holes in meshes: https://diglib.eg.org/items/bd5c3658-4de6-4336-a7bd-0baf4f5618ac
- CGAL hole filling / fairing: https://doc.cgal.org/latest/PMP_Mesh_repair/group__PMP__hole__filling__grp.html
- ogeom-mesh fill: https://docs.rs/ogeom-mesh/latest/ogeom_mesh/editable/fill/
- Blender manual: Grid Fill, Bridge Edge Loops, Shrinkwrap, Solidify, Data Transfer and Cycles baking (docs.blender.org/manual/en/latest/...)
- Blender StackExchange on solidify artefacts: questions 237310, 228855, 336023, 45827 and 233933
- mathutils BVHTree: https://docs.blender.org/api/current/mathutils.bvhtree.html
- No published method for obstacle-constrained fitting of a hidden body under fused cloth was found. Some sources were abstract-only.

## Known limitations
- The Hood/Mantle split is artificial; see above.
- The Mantle still self-intersects and intersects the arm parts at the three arm-junction stubs. These are the
  Arms v2 junction geometry, unchanged since v1.
- The right-back and both front arm-junction holes keep their v1 lens patches. The cape side of those holes spans body
  and arm boundaries, so they had no rim band.
- The scarf solid is thick (underside 1 mm above the body, outer surface up to ~4 cm away). That is fine for a rigid
  or skinned part, but cloth simulation should use the `pin` vertex group plus a thickness offset.

## Pictures (`_inspection/`)
- `cape_9x_reassembly_*_parts(.png|_solid)` vs `*_Mesh_0`: reassembled parts against the source.
- `cape_9x_cape_alone_*`, `cape_9x_exploded_*`: the parts on their own and pulled apart.
- `cape_9x_contact_rim_{below,front_low,face_opening,back_low,left_back_hole}.png`: red = contact rim (v2), orange = outer, green = underside, blue = cap.
- `cape_2x_seam_*`: crease seams on the parts and on the body.
- `cape_05_contact_*`: crease close-ups.
- `cape_00…`, `cape_1x…`: signals and labelling steps.
