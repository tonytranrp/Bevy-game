# v6 (round 5) defect log

Only **one** full iteration of the render → inspect → fix → verify loop was completed. The exit condition (two clean
iterations in a row) was **not reached**.

**Inspection coverage.** Renders were made at 2048² for 9 body views and 13 close-ups, in three modes (textured, clay, cavity),
for v3, v5 and v6, plus throat renders of the cape. They were inspected as composites at about 1/3 to 1/2 scale. They were
**not** tiled into 512 px tiles and read tile by tile, so this check is incomplete. Several close-up regions on the list
(arm junctions, mask edge R, shoulder-blade junctions, helmet dome) were rendered in iteration 1 (`scratchpad/v6/rend/it1`) but
not inspected one by one.

Severity: C = critical, M = major, m = minor. Crops are in `assets/Body/_inspection/` (`v6_defect_<ID>_before.png` / `_after.png`;
the same camera and zoom; left = textured, right = clay).

| ID | Iter | Region | View / file | Sev | Description | Fix applied | Verifying crop | Status |
|---|---|---|---|---|---|---|---|---|
| D1 | 0 (main) | Cape throat | `Cape/_inspection/v5_cape_cu_throat_r3_vs_v5.png` | C | Hood/mantle scarf crumples and shards next to the mask | Tried 3 variants of one injective-in-principle smooth field from the round-3 cape (sigma 20/25/40 mm). Hood self-intersections went 983 → 671-790, but hood–mantle went 2,229 → 2,385-3,410 and IoU fell to 0.82-0.88. **Not adopted.** The cape stays at v5 positions | `scratchpad/v6/comp/cape_throat_v5_vs_6c.png` | **OPEN** |
| D2 | 0 (main) | Upper back junction | back | M | Pale band and smear where the new armour meets the original shoulder-blade plates | 3D nearest-neighbour texture transfer for un-baked texels (replaces the UV-space fill), low-frequency flattening, seam normals blended, seam fairing | `v6_defect_D2_upper_back_smear_after.png` | **PARTIAL**: fringe reduced, junction line still visible |
| D3 | 0 (main) | Right pauldron outer edge | back | M | Thin spike | Spike/fold smoothing (the 9.7 mm outlier vertex) | `v6_defect_D3_right_pauldron_spike_after.png` | FIXED (spike gone; small edge fragments where the arm part meets the pauldron remain, minor) |
| D4 | 0 (main) | Chest strap junction | chest_strap | M | Dark pinhole / tear; cloudy grey texture | Topology clean-up, seam normals, texture flattening | `v6_defect_D4_chest_seam_after.png` | FIXED for the speck; texture still softer than the original plates (minor) |
| D5 | 0 (main) | Neck rings / collar, character's left | collar_front, neck_back | C | Crumpled, chewed ring flap; glossy sheen | Smoothing + fairing + roughness lift | `v6_defect_D5_collar_ring_after.png` | **OPEN, and the shape is no better**: the flap was smoothed into a soft, melted mass. It needs new ring geometry |
| D6 | 0 (main) | Helmet brow | brow | M | Step / notch where two plate lines meet | Smoothing only | `v6_defect_D6_brow_notch_after.png` | **OPEN** (softened) |
| D7 | 0 (main) | Left pauldron under-edge | pauldron_L_under | M | Melted edge, smeared red accent, triangular flap | none effective | `v6_defect_D7_pauldron_under_edge_after.png` | **OPEN**: the flap is identical in v5 and v6; it sits at the arm/torso junction |
| D8 | 0 (main) | Torso seam | metric | M | Seam jump 13.2° / 42.6° | G1 cotangent fairing over 25 mm | `v6_defect_D8_back_seam_after.png` | **PARTIAL**: 9.8° / 35.4° / max 87.4° (target 5.7 / 12 / 19.2) |
| D9 | 0 (main) | Pauldron hulls | colliders | M | Hand-built hulls stick out up to 26.6 mm | CoACD 1.0.x (threshold 0.008, decimated torso): 415 hulls in the pauldron/collar zones, max outward offset 4.91 mm | `scratchpad/v6/hulls6_report.json` | **REJECTED / OPEN**: the offset target is met, but in the cloth tests these hulls broke the sim (settle: stretch max 313 %, body penetration 18.9 mm, 338 self-intersections; motion: 430 %, 28.1 mm, 5,759). The v4 colliders stay in `cloth_spec.json` |
| D10 | 0 (main) | Cloth fit | metrics | C | 772 samples < 2.6 mm, max edge 6 %, arms stretch, volumes, intersections | Tried: field-carried start + PBD (diverged: p99 10 %), stage-2 push on the v6 hood (p99 7.8 %, max 24.7 %). **Not adopted** | `scratchpad/v6/cloth6.log`, `clothpush6.log` | **OPEN** (v5 cloth kept; on the v6 body: 745 samples < 2.6 mm, min 0.91 mm) |
| N1 | 1 | Torso, left back pauldron | check_bl | C | Fairing created 98 self-intersecting pairs | BVH untangle pass | `scratchpad/v6/chkBody6.json` | FIXED (1 pair, the original) |
| N2 | 1 | Head and torso | metrics | C | Clean-up left one fin triangle each (2 boundary edges, 1 non-manifold edge) | Fin faces and loose vertices removed | `scratchpad/v6/metrics_S5.json` | FIXED (0 / 0 / 0) |
| N3 | 1 | Kept vertices | metrics | C | Round-trip through Blender float32 moved kept vertices by 3e-8 m | Kept positions restored from v5 float64 | metrics_S5 kept_dev 0.0 | FIXED |
| N4 | 1 | All new armour | texel density | M | New textures were 4.8x (head) and 2.8x (torso) denser than the original atlas | Textures down-sized to 512² / 1024² | `scratchpad/v6/texel6.json` | FIXED for the ratio (1.21x / 1.39x); the per-point seam jump is still > 1.5x |
| N5 | 1 | Head new region | metrics | M | 35 degenerate faces, 48 slivers with aspect ratio > 40 | Clean-up loop stalled on them | metrics_S5 | **OPEN** |
| N6 | 1 | Neck back rings | neck_back | M | Ring bands lumpy and dented, wavy lower edge | none | `v6_12_cu_neck_back.png` | **OPEN** |

Remaining critical: D1, D5, D10. Remaining major: D2, D6, D7, D8, D9 (runtime), N5, N6.
