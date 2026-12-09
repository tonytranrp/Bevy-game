# 03 — Procedural terrain for Verdant Valley (research for `tools/terrain_bake`)

Research note, 2026-12-08. Input for agent P, who will generate the Verdant Valley heightmap
procedurally (no art-source heightmap exists). Targets: `assets/Regions/VerdantValley/terrain/`
`heightmap.r16` (1537 x 1537 samples, 1 m spacing, 0..450 m, u16 = 6.87 mm per step) + sidecar,
`normal.png`, `slope.png`, `chunk_bounds.ron`, plus `splat_0.png` / `splat_1.png` for the 8-layer
material (`src/sdk/terrain/material.rs`).
Design inputs: `Design/Environment Design/03_first_region_verdant_valley.md` (layout), `04_art_direction.md`
(realistic PBR, readable paths, one landmark per zone), `06_tech_plan.md` (spline roads, flattening),
`assets/Regions/VerdantValley/region.ron` (positions; its heights are grey-box estimates).

Conventions used below: world `x` = east, `z` = south, region centred on the origin, so grid
`col = x + 768`, `row = z + 768` (row 0 = north edge). Schematic-map points from `images/valley_layout.svg`
are converted with the manifest's rule `x = (map_x - 384) * 2`, `z = (map_y - 384) * 2`.

---

## 1. What a believable temperate valley looks like, mapped to 1.5 km / 450 m

### 1.1 Pick a geomorphic story first

The design already contains the clues of a **post-glacial mountain valley that rivers have since reworked**:
a lake in the north under peaks and cliffs, a waterfall from the north-west (a *hanging valley*), a boulder
field (rockfall or glacial erratics), and a gentler lower valley with gravel banks and meadows. Use
this story, because it explains every feature the layout needs:

| Feature in the design | Geomorphic explanation | Shape rule |
|---|---|---|
| Reservoir lake (N/NE) | Glacial trough with an over-deepened basin, closed by a rock bar | Cross-section `y = a·|d|^b` with b ≈ 1.5–2.0 (glacial U); Graf (1970) fits b = 1.5–2.0 in the Beartooth Mountains; Harbor (1992) models how ice turns a V into this parabola |
| Hydro dam | Dams sit where the valley narrows at a rock bar (a riegel): strong abutments, short crest | The valley narrows to about 200 m at crest height around z ≈ -352 |
| Rapids, gorge below the dam | The river cuts through the rock bar: a step in the long profile | Steep bedrock or cascade reach, then the gradient drops off quickly |
| Waterfall (NW) | Hanging tributary valley above the main trough | Flat-floored side basin ending in a cliff lip |
| Lower river, gravel banks, bridge | Fluvial reworking: floodplain, bars, low terraces | V-ish channel (b ≈ 1) inside a flat floodplain; terraces 2–5 m high |
| Meadow + boulder field (SW) | Alluvial / colluvial apron at the foot of the west slopes | Fan surfaces at 1–6° (Bowman 2019) |
| Cliffs (N, W edge, east ridge) | Glacially steepened walls; talus at their foot | Rock above about 45°; talus aprons at 33–37° |

### 1.2 Reference numbers from the literature

- **Channel types by bed slope** (Montgomery & Buffington 1997, field data from the Pacific Northwest): pool-riffle
  below **0.015** (15 ‰), plane-bed **0.015–0.03**, step-pool **0.03–0.065**, cascade above **0.065**. Alluvial
  reaches stop at about 0.2–0.3; anything steeper is bedrock or colluvial. In free-formed pool-riffle reaches,
  pools come every **5–7 channel widths**; in step-pool reaches every **1–4 widths**. Longitudinal profiles
  follow `S = k·A^-θ`, θ (= m/n) ≈ 0.4–0.7 (0.72 for their alluvial data); colluvial channels drain about 10³–10⁵ m².
- **Meanders**: radius of curvature / channel width is **2–3** (Leopold & Wolman 1960; Williams 1986, 194 sites,
  modal 2–3). Wavelength is about **10–14 widths**. A river is rarely straight for more than about 10 widths (Leopold & Langbein 1966).
  Sinuosity is about 1.05–1.3 in a confined mountain valley and above 1.5 for free meanders.
- **Talus / scree**: well-drained talus averages about **35°** (Chandler 1973); alpine talus rests up to
  **36.5°** (Behre 1933); dry coarse scree has a kinetic friction angle of **36–39°** (Blijenberg 1994).
- **Alluvial fans**: most are **1–6°** (Bowman 2019). Debris-flow fans are steeper: **5–15°** (de Haas et al. 2024),
  above 15° in arid California (Williams et al. 2006).
- **Soil-mantled hillslopes**: convex near the divide, then planar. Flux rises sharply as the gradient
  nears a critical slope S_c (Roering et al. 1999), so forested slopes rarely stay steeper than about 40° unless they are rock.

### 1.3 Height plan (the numbers agent P builds to)

**Conflict to fix first:** `lake_water_01` is at **y = 245 m**, but the dam crest pad is at **235 m**. A reservoir's
full supply level (FSL) must be below the crest. The usual freeboard is a few metres (USBR, *Design of Small Dams*).
**Recommendation (Option A, keeps the design's hydro head):** crest 235 m, **FSL 231 m**, dam about 75 m high, so the
river bed at the dam axis is about 160 m and the plunge pool at the spillway foot is about 150 m. Option B (gentler,
use it if the gorge cannot be made walkable around): move the whole reservoir system down 85 m (crest 150, FSL 146).
Make both values recipe parameters, `dam_crest_m` and `lake_fsl_m`.

River long profile, Option A. The centreline comes from the SVG and runs dam (272,-256) -> node 01 (72,92) -> node 02 (92,452) -> south edge (-28,768).
That is about 1.17 km of channel over a 1.07 km straight line, so sinuosity is about 1.10.

| Reach | Arc length s (m) | Bed (m) | Gradient | Type (M&B 1997) | Width w |
|---|---|---|---|---|---|
| Plunge pool | 0 | 150 | — | pool | 30 m |
| Gorge through the rock bar | 0–300 | 150 -> 45 | 35 % mean; 3–4 falls of 10–15 m, about 20 % between them | bedrock / cascade | 12–18 m |
| Rapids (stepping stones) | 300–430 | 45 -> 38 | 5.4 % | step-pool | 18 m |
| Middle river (bridge at (86,182)) | 430–820 | 38 -> 30 | 2.1 % | plane-bed | 22–26 m |
| Lower river to the valley mouth | 820–1170 | 30 -> 25 | 1.4 % | pool-riffle, bars, small meanders | 28–40 m |

The manifest's water nodes (38 m at s ≈ 430, 30 m at s ≈ 820) are kept exactly.

Valley envelope (relief above the local floor):

| Element | Elevation | Slopes |
|---|---|---|
| Floodplain / channel banks | bed + 1.5–3 m, 60–150 m wide in the plane-bed and pool-riffle reaches | < 2° |
| Fluvial terraces (village, valley mouth pad at 40 m) | 2–5 m risers above the floodplain | risers 25–33°, treads < 3° |
| West flank, mixed forest | 95–180 m (birch nodes 95–110 m) | 8–25°, gullies to 30° |
| Meadow / boulder field (SW) | 55–80 m (quartz nodes 60–70 m) | 2–8° (fan) |
| Home base terrace | **110 m**, 150 x 120 m flat | pad < 3°, surroundings 10–25° |
| East ridge crest | 230 m (south) -> 330 m (north) | flanks 25–40°, rock outcrops > 45° |
| Lake basin rim, pine forest | 240–300 m | 10–30° |
| NW peaks / fire lookout knoll | 330 m (lookout) to **400–440 m** (summits) | cliffs 45–70°, talus 33–37° |
| Region border (N, E, W) | ≥ 150 m everywhere except the river outlet (S) | closes the world visually |

Cross-section check at z = 92: river 38 m, west flank 95 m at 340 m distance (mean 9.5°), home base 110 m at
370 m (11°), ridge 250 m at 550 m (38° flank). This fits a broad glacial trough `y = 38 + 0.00185·|d|^1.8`,
with ridged noise on top.

---

## 2. Recommended generation pipeline

The approach follows Galin et al. (2019): procedural base, a short physically inspired erosion pass,
and constraints that keep authored features exact. Design positions are hard constraints, so the
base is a feature skeleton plus a smooth displacement solve, as in Hnaidi et al. (2010) (curves with
elevation, interpolated by multigrid diffusion), not raw noise. Hydrology-first generators (Génevaux et al. 2013,
river network -> terrain) and stream-power uplift models (Cordonnier et al. 2016; Schott et al. 2023) give
better drainage at 10–100 km scale. At 1.5 km with an authored river they are overkill. Section 3 covers the one
place they help.

All steps work on one `Vec<f32>` of 1537² heights in metres, plus same-sized masks.

### Step 0: Skeleton (parse, don't generate)

Read the following and turn every curve into an arc-length-sampled polyline (1 m steps):

- **`region.ron`**: pads, sites, nodes, stations, zones.
- **`water.ron`**: the river centreline with control points `(x, z, bed_m, width_m)`; the lake shoreline polygon plus `fsl_m`;
  the waterfall lip and pool; the dam axis, footprint and crest.
- **`paths.ron`**: the road and trail splines, plus widths.

Use the existing `ModifierRequest::{Paths, Water}` file names. Build a 32 m bucket grid of segments so that
closest-point queries take constant time.

```text
for each curve C: samples[i] = C.eval_arclen(i * 1.0)          // (x, z, attrs)
bucket[cell32(p)].push(segment)                                 // dilated by max influence radius
closest(p) -> (curve_id, s, signed_d, tangent)                  // search 3x3 buckets
```

### Step 1: Base shape (analytic prior + constraint diffusion)

```text
prior(p):
  (s, d) = closest(valley_axis, p)                // smoothed river line, 150 m Catmull-Rom tension
  floor  = floor_profile(s)                       // piecewise-linear from the table in 1.3
  a,b    = side == W ? (aW(s), 1.8) : (aE(s), 1.8) // b -> 2.0 in the lake trough, 1.3 below the gorge
  h      = floor + a * |d|^b
  h      = max(h, border_envelope(p))             // smoothstep up to >= 150 m within 120 m of N/E/W edges
  h      = lerp(h, lake_trough(p), lake_mask(p))  // U trough, b = 2, bed rises toward the dam
constraints = {river bed samples, lake shore at FSL+0.5, pads, dam abutments, lookout summit}
r[c]  = target[c] - prior[c] at constraint cells, 0-weight elsewhere
r     = membrane_solve(r)        // multigrid Jacobi, 7 levels (1537 -> 25), 40 sweeps per level
h     = prior + r
```

The residual solve keeps constraints exact and spreads corrections smoothly, as in Hnaidi et al. (2010),
without hand-tuning the prior.

### Step 2: Noise layers (masked)

Use the crate's existing `Fbm`, `Ridged` and `DomainWarp` (fastnoise-lite, metres). Every amplitude is multiplied by
`protect(p) = smoothstep(0, R, dist_to_constraint)`, with R = 40 m for the river, 30 m for pads and 60 m for the dam,
so constraints survive.

| Layer | Params | Amplitude | Mask |
|---|---|---|---|
| Domain warp (applied to all below) | f = 1/700, 3 oct | 60–90 m displacement | all |
| Ridged multifractal (Musgrave et al. 1989 lineage) | f = 1/480, 5 oct, gain 0.5, lacunarity 2.0, `ridge^1.6` | +120..+180 m | mountain mask (border envelope, NW peaks, east ridge) |
| fBm hills | f = 1/300, 5 oct | ±15 m (W flank), ±25 m (E flank) | `1 - floor_mask` |
| Floor undulation + terraces | f = 1/150, 3 oct; terrace quantise 3 m steps, soft 0.6 | ±1.5 m | floor mask, outside the channel |
| Detail | f = 1/40, 4 oct | ±1.5 m (soil) / ±3 m (rock) | all × protect |
| Boulder mounds (SW) | cellular, f = 1/25 | +0.5..1.0 m | meadow zone (boulders themselves are meshes) |

Domain warping is `f(p + g(p))` (Quilez, *Domain Warping*). It gives the curvy ridges that plain fBm lacks.

### Step 3: Water carving (river, lake, waterfall, dam notch)

```text
// river bed: monotone by construction
bed[i] = interp(control.bed, s_i); for i in 1..n: bed[i] = min(bed[i], bed[i-1])   // non-increasing
// morphology modulation (M&B 1997)
if slope(s) < 0.015: bed += 0.3 * sin(2π s / (6 w))            // pools every ~6 widths
if 0.03 <= slope < 0.065: bed = step_profile(s, spacing = 2.5 w, step_h = slope * 2.5 w)
// small meanders only where slope < 0.015: lateral offset of centreline
offset(s) = 1.2 w * sin(2π s / (12 w)) * meander_mask(s)        // λ ≈ 12 w, Rc ≈ 2.5 w
// cross-section at p with (s, d, curvature κ)
depth   = D(s) * (1 + 0.5 * sign(κ·d) * |κ| * w)                // deeper at the outer bank
chan    = bed(s) + depth * (1 - (1 - (|d| / (w/2)))^2)           // parabolic channel (|d| < w/2)
bank    = bed(s) + depth + smoothstep(w/2, w/2 + bank_w, |d|) * fp_rise
h       = |d| < w/2 ? chan : lerp(bank, h, smoothstep(w/2, w/2 + fp_w(s), |d|))
```

- **Channel dimensions.** Bankfull depth `D` is 1.2–2 m (width/depth about 15–20 for gravel beds). `bank_w` is 4–8 m. The floodplain
  half-width `fp_w` is 0 m in the gorge, 30 m in the step-pool reach and 60–75 m in the lower reaches.
- **Gorge.** The walls are 55–70° rock. Each fall is a discontinuity of 10–15 m over 2 m, and VFX hides it.
- **Lake.** The shore band FSL+0.5 .. FSL−2 is a 15 m littoral shelf at about 8 %. Below it, the bed drops off at 20–25° to
  FSL−25..−40 m, then rises toward the dam. Above the shore, a 3–8 m bench at 5–10° and a 1.5 m "drawdown ring"
  give reservoir realism (reservoir margins are bare between water levels; Auble et al. 2007).
- **Dam notch.** Inside the footprint polygon, set the terrain to the river-bed / apron heights. Keep the terrain at
  crest + 5 m or more for 15 m beyond each abutment so the dam is keyed into rock. Optionally output a hole mask for the
  turbine-hall tunnels and the mine entrance (`sdk/terrain` supports holes).
- **Waterfall.** The hanging-valley lip is a flat 30 m tread. The fall face is 45–60 m at 70°+. The plunge pool is 4 m deep.
  The tributary below it is carved like the river with w = 6 m and joins the main river below the gorge, around (180,-130).

### Step 4: Erosion (Section 3 gives the algorithm and parameters)

Run droplet erosion with **rain mask** = 0 on the lake and channel cells, and **hardness** 0.3 on rock and 1.0 on soil. Then run
thermal talus on cliff feet. Record the `wear`, `deposit` and `flow` maps for splats, as in Gaea's erosion outputs.

### Step 5: Constraint flattening (exact, last)

Erosion moves sediment into constrained places, so re-apply the constraints after it:

```text
for pad in pads:                           // teleport pads, stations, home base, village, entry
  target = pad.pinned_y.unwrap_or(median(h within pad.r_flat))
  for p in disc(pad.r_flat + pad.r_fall):
    t = smootherstep(1 - (sdf(p) - 0) / pad.r_fall)    // 1 inside, 0 at r_fall
    h[p] = lerp(h[p], target, t)
// choose r_fall so the transition is walkable: max d/dt of smootherstep = 1.875
r_fall >= 1.875 * |Δh| / tan(30°)         // e.g. Δh = 8 m  ->  r_fall >= 26 m
if r_fall would exceed budget: cut/fill embankment at 33° (reads as engineered)
for road in roads:                         // sample every 1 m
  z = smooth(terrain along road, 25 m window)
  z = grade_limit(z, g_max = 0.10, pinned = endpoints + switchback landings)  // fwd/bwd Lipschitz passes
  carve: flat half-width 3 m, shoulder 1.5 m, cut/fill slopes at 33–35° blended to terrain
re-carve river bed (Step 3, channel only) so the descent stays monotonic
```

Pad sizes: teleport pads have r_flat 6 m and r_fall ≥ 20 m. The home base terrace is a 150 x 120 m rounded rectangle at 110 m with r_fall 40 m.
The village is two terraces 1.5 m apart. Stations snap to the home-base terrace. The fire-lookout knoll is a summit cap that
is a local maximum within 60 m, has at least 15 m prominence and a flat r = 8 m top.

### Step 6: Final smoothing and clean-up

1. **Seam smoothing.** One 3x3 Gaussian (σ = 0.8 m), only on the outer half of each constraint's falloff band, to remove creases.
2. **Spike and pit pass.** Clamp each non-cliff cell to [min of its 8 neighbours − 0.3 m, max of its 8 neighbours + 0.3 m].
3. **Pit fill.** Priority-Flood (Barnes et al. 2014) with ε = 1 mm descent, outside the lake, plunge-pool and channel-pool masks,
   only where the fill depth is below 0.5 m. Deeper pits are reported, not filled.
4. **Clamp to [2, 448] m.** Count the clamped cells; the target is 0. Then the existing `write_terrain` quantises the heights and computes normals, slopes and bounds.

---

## 3. Erosion algorithms compared

| Method | Quality on a 1 m grid | Cost at 1537² (CPU) | Determinism | Code size |
|---|---|---|---|---|
| **Droplet / particle** (Beyer 2015; Lague 2019) | Sharp dendritic gullies and rills, fans at slope breaks; no large-scale rivers | 1–3 M droplets × 30–80 steps: about 20–60 s on 1 thread, est. 4–10 s with tile phases | Exact with counter-based RNG and a fixed processing order | ~250 lines |
| **Grid shallow-water + pipes** (Mei et al. 2007; Štava et al. 2008) | Realistic flow, wide channels, sediment fans; good for river-scale features | About 5 passes per step; 500–2000 steps; est. 15–120 s threaded | Exact (Jacobi passes, double buffers) | ~500 lines; CFL and stability tuning |
| **Thermal / talus** (Musgrave et al. 1989; Olsen 2004) | Scree aprons, softens cliffs to the angle of repose | 20–50 iterations × 8 neighbours: est. 1–3 s | Exact (Jacobi) | ~80 lines |
| **Stream power + uplift** (Braun & Willett 2013; Cordonnier et al. 2016; Schott et al. 2023) | Hydrologically consistent ridge and valley networks at km scale | O(n) per step; 100–300 steps on a coarse grid: about 10–30 s at 385² | Exact (sorted stack order) | ~400 lines + Priority-Flood |

**Recommendation.** Use droplets as the main pass and thermal talus as the second, with stream power left optional.

- **Droplets.** They give the most "eroded" look per line of code, they are deterministic, and they work after the
  authored river is carved, because droplets drain into it.
- **Thermal talus.** Run it only on the cliff mask, dilated 12 m.
- **Stream power (optional).** Run it on a 4 m grid (385²) *before* Step 2's detail noise, only on the mountain mask,
  to give the NW peaks and the east ridge dendritic spurs. Treat the river and lake as fixed base level, then upsample bicubically.
  Skip it in v1.

**Droplet implementation notes:**

- Use Lague's structure, with two fixes from his issue tracker (issue #15).
  - The speed update must be `v = sqrt(max(0, v² − Δh·g))` with Δh = h_new − h_old. The shipped `+` sign slows droplets going downhill and can produce a NaN.
  - The erosion brush must be centred on the droplet's fractional position, not on the NW node, to avoid a NW bias.
- The deposit/erode rule is Beyer's:
  - capacity `C = max(−Δh, min_slope) · v · water · K_cap`;
  - when sediment exceeds C, or the droplet moves uphill, deposit `min(Δh, sed)` (uphill) or `(sed − C)·K_dep`;
  - otherwise erode `min((C − sed)·K_ero, −Δh)` through the brush.
- **Units.** Lague's and Beyer's parameters assume heights normalised to 0..1, with per-cell gradients of order
  0.01–0.05. Run the droplets on `h / s_h` with **s_h = 15 m**, so that a 20° flank (0.36 m/m) becomes about 0.024 per cell.
  Then multiply back. This calibration rule is ours. Check it against the target incision in the table below.

Starting parameters:

| Parameter | Pass 1 (gullies) | Pass 2 (rills) | Source / note |
|---|---|---|---|
| Droplets | 1.0 per cell (2.36 M) | 0.6 per cell | About 1 per cell is the usual density (Lague used 70 k on 255²) |
| Max lifetime (steps) | 80 | 40 | Lague 30, Beyer gist 100 |
| Inertia | 0.08 | 0.05 | Lague 0.05; Beyer recommends about 0.1 |
| K_cap / min_slope | 4.0 / 0.01 | 4.0 / 0.01 | Lague |
| K_ero / K_dep | 0.3 / 0.25 | 0.3 / 0.3 | Lague 0.3 / 0.3 |
| Evaporation | 0.015 | 0.02 | Lague 0.01 |
| Gravity | 4 | 4 | Lague 4, Beyer 10 |
| Brush radius (cells = m) | 4 | 2 | Lague 3 |
| Hardness multiplier | rock 0.3, soil 1.0 | same | — |

**Target outcomes** (tune until met; print them):

| Measure | Target |
|---|---|
| Mean absolute change on the flanks | 0.3–1.5 m |
| Gully incision | 2–6 m |
| Cells changed by more than 8 m | < 1 % |
| Deposited volume / eroded volume | 0.85–1.0 (the rest leaves via the river) |

**Thermal pass:**

- Rule: move `c·(Δ − T·dist)` toward the lower neighbours, in proportion to their excess.
- Talus `T = tan 35°` (0.70), with `dist` = 1 or √2. Rock cells use `tan 60°`, so cliffs survive.
- `c = 0.5`, 30 iterations, Jacobi with two buffers.
- Olsen (2004) also gives a game-oriented variant that flattens walkable areas. It is worth trying on the meadow.

**Grid model** (if droplets prove too "scratchy" on the floodplain). These are public-implementation starting values, not Mei's published ones:

| Parameter | Value |
|---|---|
| dt | 0.02 |
| Pipe area and length | A = l² = 1 |
| g | 9.81 |
| K_c | 0.1–1.0 |
| K_s | 0.3–0.5 |
| K_d | 0.3–1.0 |
| K_e | 0.01–0.05 |
| Rain | 0.01 m per step on the rain mask |

Scale the outflow with `K = min(1, d·l² / (Σf·dt))`, as in Mei's paper, to keep water non-negative.

**Determinism and speed (droplets):**

- **Random numbers.** Draw each droplet's start from `hash64(seed, pass, tile, i)` (SplitMix64 finaliser), not from a shared RNG stream.
- **Tile phases.** Cut the grid into 256 m tiles and run them in 4 phases (2x2 colouring). Inside a phase, tiles run in
  parallel, and each tile processes its droplets sequentially. A droplet's reach (lifetime 80 + brush radius 4 = 84 m) is
  under half the gap between same-colour tiles, so writes never race.
- **Result.** The output is independent of thread count. Lague's GPU version has a known data race (issue #10).
- **Threads.** The crate already parallelises rows with `std::thread::scope` in `generate.rs`. Keep that helper; it needs no new dependency.
  `rayon 1.12` is already in `Cargo.lock`, so adding it would also cost nothing.

---

## 4. Splat and biome rules from derived maps

### 4.1 Derived maps

Compute them all on the **dequantised** heights, exactly as `write_terrain` does:

- **Slope (degrees).** Uses the game's `heightfield.rs` normals.
- **Aspect.** North = −Z.
- **Curvature.** Laplacian at 3 scales (3, 9, 27 m); convex > 0.
- **Flow accumulation A (m²).** D∞ routing (Tarboton 1997) on the Priority-Flood-filled copy.
- **Topographic wetness index.** `TWI = ln(A_specific / tan β)` (Beven & Kirkby 1979), with tan β ≥ 0.001.
- **Distance to water and height above water.** Height above the nearest river-bed sample + D, or above FSL.
- **Erosion maps.** `wear` / `deposit` from the droplet pass, and `talus_deposit` from the thermal pass.
- **Zone masks** from `region.ron`.

TWI depends on resolution, so use percentile thresholds per region instead of absolute values.

### 4.2 Layer rules (slots fixed by `assets/config/terrain.ron`)

`splat_0.rgba` = grass, dirt, gravel, rock; `splat_1.rgba` = moss, sand (used as wet sand/silt), dry grass, scree.
`ss(a, b, x)` is smoothstep. Weights are computed, blurred with σ = 1 m, then normalised. Byte rounding uses the
largest-remainder method so the 8 channels sum to exactly 255. The shader's height blend (`height_blend_depth` 0.25) then sharpens the borders.

| Layer | Weight rule (before normalising) |
|---|---|
| **rock** (3) | `ss(38°, 45°, slope)` + `0.6·ss(0.15, 0.4, curv9)·ss(25°, 35°, slope)` (convex ridges) + `0.5·[wear_pctl > 95 and slope > 30°]`. This matches `triplanar_slope_deg (32, 48)` and keeps the 45° controller limit visible (see Section 5). |
| **scree** (7) | `ss(0.2, 0.6 m, talus_deposit)` + `[28° < slope < 40° and rock within 40 m upslope]` + `[h > 330 m and slope < 40°]·0.7` |
| **gravel** (2) | River bars: `|d| < w/2 + 6 m and height above water < 1.5 m and slope < 14°`. Rapids and gorge beds. The road: spline SDF ≤ 3 m with 1 m fade, so roads read as lighter (art direction). Fan apexes: `deposit_pctl > 90 and slope < 10°`. |
| **sand / silt** (5) | `dist_water < 4 m and height above water < 0.6 m and slope < 12°` (inner bends; bars in the pool-riffle reach). Lake drawdown ring FSL−2..FSL+1.5 m. |
| **moss** (4) | `TWI_pctl > 70 and 5° < slope < 30° and aspect within ±60° of north`, × forest mask; boulder-field cells with `curv3 > 0.1`. |
| **dirt** (1) | Trails (SDF ≤ 1.2 m, fade 0.8 m). Gully floors with `A > 2,000 m²` and `slope > 15°` (colluvial channels, Montgomery & Buffington 1997 Fig. 5). Forest floor × `ss(15°, 25°, slope)·(1 − ss(35°, 40°, slope))`. Terrace risers. |
| **dry grass** (6) | `aspect within ±60° of south and 10° < slope < 30° and h > 150 m and TWI_pctl < 40`; alpine `h > 320 m and slope < 28°`. |
| **grass** (0) | Default: `(1 − ss(22°, 30°, slope))·(1 − ss(300, 340 m, h))`. Wet meadow boost ×1.3 where `TWI_pctl > 85` on the floodplain (`fp_mask`). |

Also export grass and tree **density masks** (L8) from the same weights for `sdk/foliage` and bevy_grass later. This follows
the Ghost Recon Wildlands practice of driving scatter and splat from slope/height/flow masks (Werlé & Martinez 2017). Gaea
recommends layering 2–3 erosion passes and using their wear/deposit/flow outputs for texturing (Gaea docs).

---

## 5. Gameplay constraints and how generation enforces them

| Constraint | Number | How generation enforces it |
|---|---|---|
| **Walkable slope** | Controller `walk.max_slope_deg = 45` (`src/sdk/physics/config.rs`); Tnua's default is 90°. Design margin: **≤ 40°** for any intended route | Pads and roads are flattened last (Step 5), with falloff radii from the smootherstep bound. Talus targets 35°, so scree aprons are walkable ramps to the cliff feet. |
| **Readable non-walkable terrain** | Everything above 45° should *look* like rock | The rock splat is full at 45° and starts at 38°. Validation counts cells with slope > 45° and rock weight < 0.5 (target < 0.5 %). |
| **Connectivity** | Every pad, station, site and resource node reachable from the entry pad | Flood fill over 8-neighbour edges with `|Δh|/dist ≤ tan 40°`, excluding the lake and channel water deeper than 0.8 m. Unreachable targets fail the bake. |
| **Roads** | Grade ≤ 10 % sustained, ≤ 15 % on switchback landings; cross-slope ≤ 4 %; width 5–6 m | `grade_limit` plus cut and fill. The road from the home base (110 m) to the crest (235 m) needs about 1.3 km of length at 10 %; the SVG route is about 0.6 km, so add switchbacks (the tool prints the deficit). |
| **Trails** | Grade ≤ 15 %, steps allowed above that (stone-step meshes) | Same limiter with g_max 0.15; report the segments that need steps. |
| **Sight lines** | Home base deck (442,112,162) to dam crest (272,235,−388), the lobby vista: the terrain must stay ≥ 5 m below the eye-to-crest line except in the last 30 m. The dam should be visible from ≥ 50 % of walkable cells; the waterfall from the bridge | During generation, a sight-line SDF caps the heights along the protected corridors (`h = min(h, line_z − 5)`, feathered 20 m). The viewshed is checked on a 4 m grid (385² cells × about 250 ray steps, under 1 s threaded). |
| **Landmarks** | One silhouette per zone (art direction) | The lookout knoll has ≥ 15 m prominence and is the highest point within 60 m; the dam has open sky behind it from the valley floor (peaks set back ≥ 200 m north of the crest). |
| **Region edge** | No view off the map | Border envelope ≥ 150 m on N, E and W; the only low gap is the river outlet at the south edge. |
| **Collider and LOD** | Physics = LOD 0 mesh (`heightfield.rs`) | No single-cell spikes (Step 6); pads are flat over whole cells so feet don't jitter. |

---

## 6. Validation metrics the tool prints and tests

Print a report (`terrain/source/bake_report.ron` plus stdout) and fail the bake on the hard limits.

1. **Slope histogram** in 5° bins, total and per zone. Targets:
   - river corridor: 80 % of cells under 10°;
   - forests: median 12–25°;
   - whole map: 5–15 % above 45°;
   - **0 %** above 3° inside pads and terraces.
2. **Pads**: max slope inside `r_flat` ≤ 2° (teleport) or ≤ 3° (terraces); |h − target| ≤ 0.05 m after quantisation.
3. **River**:
   - bed samples are non-increasing downstream (tolerance: 1 LSB = 6.9 mm);
   - each reach's mean gradient sits inside its M&B band from 1.3;
   - water nodes match within 0.5 m;
   - the channel is never shallower than 0.8 m below the banks.
4. **Drainage**:
   - Priority-Flood fill depth is ≤ 0.05 m outside the allowed basins (lake, plunge pool, channel pools);
   - every cell's D8 path ends at the river, the lake or the south outlet;
   - print the pit count and the largest pit volume.
5. **Lake**: closed shoreline at FSL apart from the dam gap; basin volume; no terrain above FSL inside the shore polygon.
6. **Walkability**: the connectivity result for every manifest target; the area of the walkable component.
7. **Roads and trails**: maximum grade, total cut and fill volume, switchback deficit.
8. **Sight lines and viewshed**: clearance along the protected corridors; percentage of walkable cells that see the dam.
9. **Erosion budget**: eroded and deposited volumes, mean and maximum change, and the share of cells changed by more than 8 m.
10. **Range use**: min and max height, clamped-cell count (must be 0), and the u16 histogram, to check the range is not wasted.
11. **Manifest agreement**: `terrain(x, z) − y` for every manifest position. Write a proposed `y` list so the grey-box
    heights can be updated in `region.ron` by hand or by a follow-up tool.
12. **Determinism**: a hash of the u16 heightmap bytes plus the splat bytes (FNV-1a or `blake3`; `blake3` 1.8 is already in `Cargo.lock`).
    - Same machine: identical across runs and across thread counts 1, 4 and N.
    - Across platforms: transcendental `f32` functions (`sin`, `powf`, `exp`) come from the platform's libm and may differ
      by 1 ulp. Either use only `+ − × ÷ sqrt` in hot paths or compute transcendentals with a pure-Rust libm.
      Cross-platform equality is asserted as max |Δ| ≤ 1 LSB, not as an equal hash.

---

## 7. Implementation plan for `tools/terrain_bake`

### 7.1 CLI and data

- **New subcommand**: `cargo run -p terrain_bake -- generate <Region> [--report-only] [--stage <name>] [--dump-stages]`.
  - It reads `assets/Regions/<Region>/terrain/source/procedural.ron` (the recipe: seed, height plan, noise, erosion and constraint parameters),
    `region.ron`, `water.ron` and `paths.ron`.
  - It writes the existing five game files (`write_terrain`) plus `splat_0.png`, `splat_1.png`, `masks/*.png` and `bake_report.ron`.
  - It also writes `source/heightmap_src.png` (16-bit) with its sidecar, so an artist can retouch the result and re-run the existing `bake` path.
  - `--dump-stages` writes a PNG after each step (debugging).
- **Manifest parsing.** Parse `region.ron` into a tool-side mirror struct (serde ignores unknown fields). The tool must not depend on Bevy.

### 7.2 Module layout

```text
tools/terrain_bake/src/
  procedural/
    mod.rs          // run(): stage order, timings, report assembly
    recipe.rs       // procedural.ron schema + validation (typed errors, like sdk/world/validate.rs)
    skeleton.rs     // region/water/paths -> polylines, pads, masks; bucket grid
    spline.rs       // Catmull-Rom / cubic Bezier, arc-length tables, closest point
    sdf.rs          // polygon / capsule / disc SDFs, smoothstep, smootherstep
    shape.rs        // prior (power-law valley, border envelope, lake trough) + multigrid membrane solve
    layers.rs       // masked noise layers (uses crate::noise, crate::bake_noise)
    water.rs        // river bed profile, morphology, cross-sections, lake, waterfall, dam notch
    constraints.rs  // pads, terraces, roads (grade_limit, cut/fill), sight-line caps
    erosion/
      droplet.rs    // Beyer/Lague with fixes; tile-phase scheduler
      thermal.rs    // talus relaxation, hardness-aware
      stream_power.rs // optional (feature-gated), Braun & Willett implicit solver
    hydro.rs        // Priority-Flood (+ε), D8/D-inf directions, accumulation, TWI
    derived.rs      // slope, aspect, multi-scale curvature, distance transforms
    splat.rs        // layer rules -> 8 weights -> 2 RGBA8 PNGs (largest-remainder)
    validate.rs     // metrics from Section 6, hard limits -> BakeError
    rng.rs          // splitmix64 counter hash
    par.rs          // row / tile-phase parallel helpers (std::thread::scope)
```

`pipeline.rs` gets the real `RiverCarve` / `RoadFlatten` `HeightModifier`s built from `water.rs` / `constraints.rs`, so `bake --water --paths`
works on hand-made sources too.

### 7.3 Tests

Run them on small grids (129², 257²) so `cargo test -p terrain_bake` stays under about 10 s.

| # | Test | Asserts |
|---|---|---|
| 1 | `spline_closest_point_matches_brute_force` | Bucket query equals an O(n) scan (proptest) |
| 2 | `river_bed_is_monotonic` | Bed samples non-increasing for random control points |
| 3 | `river_hits_manifest_water_nodes` | ≤ 0.5 m at the nodes |
| 4 | `membrane_solve_keeps_constraints_exact` | Residual 0 at constraint cells; Laplacian ≈ 0 elsewhere |
| 5 | `pad_flatten_is_flat_and_walkable` | Max slope inside the pad ≤ 2°, in the falloff ≤ 30° |
| 6 | `grade_limit_respects_g_max_and_pins` | Max \|dz/ds\| ≤ g_max; endpoints unchanged |
| 7 | `droplet_conserves_mass` | Eroded − deposited − outflow ≈ 0 (1e-3 relative) |
| 8 | `droplet_speed_never_nan` | Covers the sign bug from Lague issue #15 |
| 9 | `droplet_result_independent_of_threads` | Hash equal at 1, 2 and 8 threads |
| 10 | `thermal_converges_to_talus` | Max slope ≤ 35° + ε on a soil cone after N iterations; rock untouched |
| 11 | `priority_flood_drains_everything` | Every cell drains to an edge outlet; matches Barnes' reference on fixtures |
| 12 | `accumulation_sums_to_area` | Outlet accumulation = total area (D8 and D∞) |
| 13 | `splat_weights_sum_to_255` | Every texel, both maps |
| 14 | `splat_rules_on_synthetic_slopes` | 50° -> rock dominant; floodplain -> grass or gravel; north-facing wet -> moss |
| 15 | `connectivity_detects_cliff_barrier` | A synthetic wall makes the target unreachable |
| 16 | `full_region_golden_hash` (`#[ignore]`, run in the bake CI job) | The 1537² Verdant Valley hash equals the committed hash; report limits pass |
| 17 | `recipe_validation_rejects_bad_values` | Lake FSL ≥ crest, negative widths, overlapping pads -> typed errors |

### 7.4 Order of work

1. Skeleton, shape and water, with no erosion. Check the report and the stage PNGs.
2. Constraints and validation, including connectivity and sight lines.
3. Droplet and thermal erosion, tuned to the Section 3 targets.
4. Derived maps and splat.
5. Optional stream power on the peaks.

Expected full-size run time (8–16 threads, estimated; measure on 513² first and scale):

| Stage | Time |
|---|---|
| Skeleton and shape | about 2 s |
| Noise | 1–2 s |
| Water and constraints | 1–2 s |
| Droplets | 5–10 s |
| Thermal | 1–3 s |
| Hydrology and derived maps | 2–3 s |
| Splat and PNG encoding | 2–4 s |
| **Total** | **under 30 s** |

---

## References

- Auble, G. T., Shafroth, P. B., Scott, M. L., Roelle, J. E. (2007). *Early Vegetation Development on an Exposed Reservoir: Implications for Dam Removal.* Environmental Management 39(6). https://pmc.ncbi.nlm.nih.gov/articles/PMC1866215/
- Barnes, R., Lehman, C., Mulla, D. (2014). *Priority-Flood: An Optimal Depression-Filling and Watershed-Labeling Algorithm for Digital Elevation Models.* Computers & Geosciences 62. https://richard.science/sci/2014_depressions.pdf (doi:10.1016/j.cageo.2013.04.024)
- Behre, C. H. (1933). *Talus Behavior above Timber in the Rocky Mountains.* Journal of Geology 41. https://doi.org/10.1086/624074
- Beven, K. J., Kirkby, M. J. (1979). *A physically based, variable contributing area model of basin hydrology.* Hydrological Sciences Bulletin 24(1). https://doi.org/10.1080/02626667909491834
- Beyer, H. T. (2015). *Implementation of a method for hydraulic erosion.* Bachelor's thesis, TU München. http://www.firespark.de/resources/downloads/implementation%20of%20a%20methode%20for%20hydraulic%20erosion.pdf
- Blijenberg, H. (1994). *In-situ strength tests of coarse, cohesionless debris on scree slopes.* Engineering Geology. https://citeseerx.ist.psu.edu/viewdoc/summary?doi=10.1.1.579.4904
- Bowman, D. (2019). *Slope Gradients*, in *Principles of Alluvial Fan Morphology.* Springer. https://link.springer.com/chapter/10.1007/978-94-024-1558-2_3
- Braun, J., Willett, S. D. (2013). *A very efficient O(n), implicit and parallel method to solve the stream power equation governing fluvial incision and landscape evolution.* Geomorphology 180–181. https://doi.org/10.1016/j.geomorph.2012.10.008
- Chandler, R. J. (1973). *The Inclination of Talus, Arctic Talus Terraces, and Other Slopes Composed of Granular Materials.* Journal of Geology 81(1). https://www.journals.uchicago.edu/doi/10.1086/627804
- Cordonnier, G., Braun, J., Cani, M.-P., Benes, B., Galin, É., Peytavie, A., Guérin, É. (2016). *Large Scale Terrain Generation from Tectonic Uplift and Fluvial Erosion.* Computer Graphics Forum 35(2). https://doi.org/10.1111/cgf.12820
- de Haas, T., Lau, C.-A., Ventra, D. (2024). *Debris-Flow Watersheds and Fans: Morphology, Sedimentology and Dynamics.* Springer. https://research-portal.uu.nl/ws/files/257110808/978-3-031-48691-3_2.pdf
- Gaea documentation (QuadSpinner). *Erosion*, *Erosion_1 (Classic)*, *Erosion2* nodes. https://docs.gaea.app/reference/nodes/simulate/erosion.html, https://docs.gaea.app/using/using-gaea/understanding-erosion/erosion_1.html
- Galin, É., Guérin, É., Peytavie, A., Cordonnier, G., Cani, M.-P., Benes, B., Gain, J. (2019). *A Review of Digital Terrain Modeling.* Computer Graphics Forum 38(2), Eurographics STAR. https://perso.liris.cnrs.fr/eric.galin/Articles/2019-star.pdf
- Génevaux, J.-D., Galin, É., Guérin, É., Peytavie, A., Benes, B. (2013). *Terrain generation using procedural models based on hydrology.* ACM TOG 32(4). https://doi.org/10.1145/2461912.2461996
- Graf, W. L. (1970). *The Geomorphology of the Glacial Valley Cross Section.* Arctic and Alpine Research 2(4). https://doi.org/10.1080/00040851.1970.12003589
- Harbor, J. M. (1992). *Numerical modeling of the development of U-shaped valleys by glacial erosion.* GSA Bulletin 104(10). https://pubs.geoscienceworld.org/gsa/gsabulletin/article-abstract/104/10/1364/182643/
- Hnaidi, H., Guérin, É., Akkouche, S., Peytavie, A., Galin, É. (2010). *Feature based terrain generation using diffusion equation.* Computer Graphics Forum 29(7). https://perso.liris.cnrs.fr/eric.galin/Articles/2010-terrain.pdf
- Lague, S. (2019). *Hydraulic-Erosion* (Unity project; `Erosion.cs`; issues #10, #15). https://github.com/SebLague/Hydraulic-Erosion
- Leopold, L. B., Langbein, W. B. (1966). *River Meanders.* Scientific American 214(6). https://facultyweb.kennesaw.edu/jdirnber/docs/Leopold%20Riv%20Meand%201966.pdf
- Leopold, L. B., Wolman, M. G. (1960). *River meanders.* GSA Bulletin 71(6). https://pubs.usgs.gov/publication/70185557
- Mei, X., Decaudin, P., Hu, B.-G. (2007). *Fast Hydraulic Erosion Simulation and Visualization on GPU.* Pacific Graphics. http://www-evasion.imag.fr/Publications/2007/MDH07/
- Montgomery, D. R., Buffington, J. M. (1997). *Channel-reach morphology in mountain drainage basins.* GSA Bulletin 109(5). https://www.fs.usda.gov/rm/boise/publications/watershed/rmrs_1997_montomeryr001.pdf
- Musgrave, F. K., Kolb, C. E., Mace, R. S. (1989). *The synthesis and rendering of eroded fractal terrains.* SIGGRAPH '89. https://dl.acm.org/doi/10.1145/74334.74337
- Olsen, J. (2004). *Realtime Procedural Terrain Generation.* University of Southern Denmark. https://web.mit.edu/cesium/Public/terrain.pdf
- Quilez, I. *Domain Warping.* https://iquilezles.org/articles/warp/
- Roering, J. J., Kirchner, J. W., Dietrich, W. E. (1999). *Evidence for nonlinear, diffusive sediment transport on hillslopes and implications for landscape morphology.* Water Resources Research 35(3). https://agupubs.onlinelibrary.wiley.com/doi/10.1029/1998WR900090
- Schott, H., Paris, A., Fournier, L., Guérin, É., Galin, É. (2023). *Large-scale Terrain Authoring through Interactive Erosion Simulation.* ACM TOG 42(5). https://doi.org/10.1145/3592787
- Štava, O., Beneš, B., Brisbin, M., Křivánek, J. (2008). *Interactive Terrain Modeling Using Hydraulic Erosion.* SCA 2008. https://www.cs.purdue.edu/homes/bbenes/papers/Stava08SCA.pdf
- Tarboton, D. G. (1997). *A new method for the determination of flow directions and upslope areas in grid digital elevation models.* Water Resources Research 33(2). https://doi.org/10.1029/96wr03137
- U.S. Bureau of Reclamation (1987). *Design of Small Dams*, 3rd ed. https://damtoolbox.org/images/2/2a/Design_of_Small_Dams_Document.pdf
- Werlé, G., Martinez, B. (2017). *Ghost Recon Wildlands: Terrain Tools and Technology.* GDC 2017. https://666uille.wordpress.com/2017/03/08/ghost-recon-wildlands-terrain-tools-and-technology/
- Williams, G. P. (1986). *River meanders and channel size.* Journal of Hydrology 88. https://www.usgs.gov/publications/river-meanders-and-channel-size
- Williams, R. M. E., Zimbelman, J. R., Johnston, A. K. (2006). *Aspects of alluvial fan shape indicative of formation process.* GRL 33. https://doi.org/10.1029/2005gl025618
