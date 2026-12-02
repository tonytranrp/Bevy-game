# v3 shoulder rounding - defect log

Each entry has a before / after crop at the same camera (2048 px close-ups): `v3_defect_<id>_before_after.png` (left = v2, right = v3).
Severity: critical / major / minor. Status after the last check.

| Id | Side, view | Defect | Severity | Status |
|---|---|---|---|---|
| D01 | L top | v2: top is a flat sawn-off cut face (30.6 deg plane) with a jagged rim | critical | **fixed**: rounded cap, crown 0.8 mm below the old plane, fillet into the wall, no plateau edge |
| D02 | L top-inner | v2: thin fin at the front-outer corner; v3: the seam to 02 wraps the 02 plate tip, so a narrow bevelled tab (~3 x 7 mm) stays | major | **open**: seam-forced (moving it would move the 01/02 seam vertices, rule B4) |
| D03 | L top | v2: fin / flap at the back-outer corner; v3: lobe of the seam outline with a small knob and a glossy lip at its base | major | **open**: seam-forced lobe; knob reduced, not removed |
| D04 | R top (cavity) | v2: open slivers / 44 self-intersecting face pairs in the rebuilt top; v3: clean cap with one soft dent at the back where the outline notches | major -> minor | **fixed** (0 self-intersections); dent remains (minor) |
| D05 | R top (cavity) | v2: jagged rim and slivers on the inner edge; v3: tight bright fillet line where the wall is only 3-5 mm tall | minor | **open**: fillet radius limited by the 1 mm envelope rule |
| D06 | R top-inner (tex) | v2: flat untextured cap texture (uniform dark patch); v3: plate texture, band stats matched (see README) | major | **fixed** |
| D07 | L top-outer (cavity) | v2: sharp 90 deg rim with stepped wall; v3: rolled edge, faint wrinkles near the front-outer tab | minor | **open** (minor) |
| D08 | L top-front (tex) | v2: flat cap; v3: scratched gunmetal plate; at 11 px/mm the 0.93 px/mm texels look soft (same as the atlas) | minor | accepted |
| D09 | R three-quarter front | v2: jagged rim / flap edge; v3: thin kept wall strip (1.6 mm) below the cap, smoother rim | minor | **fixed** (rim), strip is original armour |
| D10 | L top (cavity tile r1c2) | small radial dent at the outer edge where the strip ends (fin-zone border) | minor | **open** |
| D11 | both, cloth | motion test: 6.9 mm body penetration at Torso_back_lower (limit 6 mm; v7 3.75 mm), p99 6.1 mm; stretch max 21.6 % vs 20.6 % | major | **open** (simulation metric, no picture crop): region is far from the shoulders; two hull variants tried (depth-2: arms stretch p99 8.3 %; depth-3 kept: arms 2.85 %) |

## Check history
- Check 1 (iteration with v2-style cut): crease of 55-60 deg at the blend line (profiles turned within < 1 mm), apex star, slits at fin zones,
  9-13 dome self-intersections -> fixed by the fillet + thin-plate crown, fin-zone handling and the tongue ridge.
- Check 2 (final files, `cuD` close-ups, 44 + 6 tile sheets): D02, D03 major remain (seam-forced); D05, D07, D10 minor.
- Exit criterion "two consecutive checks with 0 major" was **not reached**; ceiling reached with D02, D03 and D11 open.
