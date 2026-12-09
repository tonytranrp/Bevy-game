# 10 - Living world: weather effects on play, animal day cycles, plant wind, world pacing

Research input for the next layer of the living world on top of what exists: `WorldClock`, `WeatherState` +
`WeatherBlend` (wetness), `WindState`, `SunState`, `FogBlend` (`logic/time_weather`), the region data in
`assets/Regions/<R>/region.ron`, and the design in `Design/Environment Design/05_living_world.md`. It does not repeat
aerial perspective and LOD-popping numbers (`02_human_vision_and_camera.md`, section 6), slope / slide limits for
traversal (`04_traversal_and_climbing.md`, section 3.5), push impulses and stumbles (`05_balance_reaction_and_hit_response.md`,
sections 1 and 4), creature perception (`08_npc_perception_and_ai.md`) or ambience audio (`09_spatial_audio_and_soundscape.md`).

Subject: the Sentinel, 1.857 m, ~0.6 m wide, 120 kg controller mass, walk 4.0 m/s, sprint 7.5 m/s, crouch 1.6 m/s
(`assets/config/controller.ron`). Region: Verdant Valley, 1,536 x 1,536 m.

Tags: **[R]** cited (URL inline), **[D]** derived here, **[T]** tuning proposal.

---

## 1. Wet surfaces and traction

### 1.1 Friction numbers

| Surface | Typical friction coefficient | Source |
|---|---|---|
| Ice | 0.05-0.1 | [R] https://www.nature.com/articles/s41598-025-34956-7/tables/1 (legged-robot terrain table) |
| Wet grass / sand | 0.2-0.4 | same |
| Concrete / soil | 0.4-0.6 | same |
| Wood flooring | 0.4-0.7 | same |
| Asphalt / dry ground | 0.6-0.8 | same |
| Rubber tyre on wet pavements, skidding at 30 mph | 0.35-0.77 by pavement; penetration macadam 0.20-0.28; untreated gravel 0.68-0.71 | [R] https://trid.trb.org/View/105066 |

Human gait needs a minimum. The available friction associated with slip probabilities of 1 in 20, 200, 10,000,
100,000 and 1,000,000 during straight level walking was **0.24, 0.27, 0.29, 0.34 and 0.36** (Pye & Harrison, as
reported in [R] https://www.jniosh.johas.go.jp/en/publication/doc/ICFPP42.pdf). A walker's peak *utilized* friction,
combined with the floor's available friction, classified slips with 89.5 % accuracy [R]
(https://doi.org/10.1080/00140130600665687). Moisture has "a large effect on traction" that is shoe- and
surface-specific [R] (https://doi.org/10.1080/19424280.2011.653992); outdoor soles differ strongly on wet granite and
ice [R] (https://doi.org/10.1007/s12283-026-00561-8).

### 1.2 What it means on slopes [D]

On a slope of angle theta the friction needed just to stand is tan(theta); walking adds roughly the level-gait demand
(~0.2-0.25 from 1.1). The steepest comfortable walking slope is therefore about atan(mu_available - 0.2):

| Surface (dry -> wet) | mu dry | Max comfortable slope dry | mu wet | Max comfortable slope wet |
|---|---|---|---|---|
| Rock / concrete | 0.6 | 22 deg | 0.4 | 11 deg |
| Packed soil / gravel path | 0.6 | 22 deg | 0.35 | 9 deg |
| Grass | 0.45 | 14 deg | 0.25 | 3 deg |
| Mud | 0.35 | 9 deg | 0.15 | 0 deg (slides) |
| Wet metal (dam grating, Sentinel steel feet) | 0.5 | 17 deg | 0.25 | 3 deg |

(mu values: read from 1.1 ranges; grass, mud and steel-on-metal are [T] picks inside them.) Read literally, wet grass
would forbid every hill; that is why games soften wetness into speed and control penalties rather than hard limits.

### 1.3 How fast surfaces get wet and dry [T]

Wetness should lag rain: surfaces read wet after ~1-2 mm of rain (a few minutes of heavy rain), puddles after ~5 mm,
and dry over 30-90 game-minutes depending on sun elevation, cloud and wind. The game already tracks a wetness value in
`WeatherBlend`; this adds a per-surface response.

### For this game

1. Add `surface_friction` per terrain splat layer and per structure `SurfaceKind` in a `surfaces.ron` (or the terrain
   layer table in `terrain.ron`), with dry and wet values; effective mu = lerp(dry, wet, wetness).
2. Map mu to **controller knobs, not to a physics friction coefficient**: scale acceleration and deceleration by
   clamp(mu / 0.6, 0.45, 1.0), raise the turn-rate cap's smoothing, and lower the walkable/slide angle of doc 04 3.5 by
   the table above but never below 15 deg on paths (paths are authored to stay walkable) [T].
3. Wet + sprint + downhill > 15 deg: chance-free, deterministic **slip stumble** through doc 05's stumble path when the
   required friction (tan theta + 0.25) exceeds available friction for more than 0.3 s [D/T]. No random slips.
4. Show wetness: darker, glossier materials and the wet footstep layer (doc 09 section 5) are the player's warning;
   never penalise traction without a visible and audible cue.

---

## 2. Wind force on a tall body

### 2.1 Human references

Extended land Beaufort scale at 1.75 m height [R]
(http://simba.ara.bme.hu/oktatas/tantargy/NEPTUN/BMEGEATMW09/2012-2013-I/ea_lecture/WIND%20COMFORT%20STUDIES.pdf):

| Beaufort | m/s | Effect on people |
|---|---|---|
| 5 | 5.6-7.5 | force felt on body, danger of stumbling when entering a windy zone |
| 6 | 7.6-9.7 | difficult to walk steadily; **sideways force about equal to forward walking force** |
| 7 | 9.8-12.0 | inconvenience when walking |
| 8 | 12.1-14.5 | generally impedes progress, great difficulty with balance in gusts |
| 9 | 14.6-17.1 | people blown over |

Penwarden: a mean of 5 m/s is the onset of discomfort, > 10 m/s definitely unpleasant, > 20 m/s can be dangerous [R]
(https://www.safetylit.org/citations/index.php?citationIds=citjournalarticle_57194_29&fuseaction=citations.viewdetails).
Gusts matter more than means: with gusts to 20 m/s people had difficulty with balance, and a rise from 12 to 23 m/s in
2-3 s forced some to their hands and knees [R] (https://web.mit.edu/parmstr/Public/NRCan/CanBldgDigests/cbd174_e.html).
Drag is F = q Cd A with q = 1/2 rho v^2, growing with the square of wind speed [R]
(https://mbj.episciences.org/en/articles/14554/download).

### 2.2 The Sentinel [D]

Frontal area 1.857 x 0.6 ~ 1.1 m^2; with Cd ~0.9 take **CdA ~1.0 m^2** [T]. rho = 1.225 kg/m^3, weight
W = 120 x 9.81 = 1,177 N.

| Wind (m/s) | Drag (N) | F / W | Gust impulse over 0.5 s (N s) | Doc 05 response for that impulse |
|---|---|---|---|---|
| 5 | 15 | 0.01 | 8 | none |
| 10 | 61 | 0.05 | 31 | absorbed in place |
| 15 | 138 | 0.12 | 69 | hip strategy |
| 20 | 245 | 0.21 | 123 | one step |
| 25 | 383 | 0.33 | 191 | one long step |

For a 75 kg human with an assumed CdA ~0.7 m^2 [T], the Beaufort 9 "blown over" band (~16 m/s) gives F / W ~0.15
[D]. The Sentinel reaches F / W = 0.15 at sqrt(0.15 x 1,177 x 2 / 1.225) ~ **17 m/s**: being heavier per frontal area,
it should tolerate slightly more wind than a person but not shrug off a storm.

### For this game

1. Apply wind as a horizontal force on the Tnua body in `FixedUpdate`: F = 0.5 rho CdA (v_wind - v_body)^2 along the
   relative wind, with `CdA` in `controller.ron` (crouch: 0.6x) [D/T]. Use the gust component of `WindState`, not
   only the mean.
2. Feed gust peaks into doc 05's impulse path (table above) so storms make the Sentinel brace, step and, past
   ~25 m/s, stumble; exposed ridges (Gale Ridge later) multiply local wind by terrain exposure.
3. Cap walking slow-down into a headwind at ~15 % below Beaufort 8 so travel stays pleasant [T].
4. Show it: cape cloth, dust and grass motion must lead the force by ~0.2 s so players read gusts before the push
   (doc 05's reaction floor) [T].

---

## 3. Fog, rain and what can be seen and heard

### 3.1 Definitions

- **Fog** is when droplets reduce horizontal visibility below **1 km**; above that it is **mist** [R]
  (https://cloudatlas.wmo.int/en/fog-compared-with-mist.html).
- **Meteorological optical range (MOR)**: path length that reduces a collimated beam to **5 %** of its flux [R]
  (https://old.wmo.int/extranet/pages/prog/www/IMOP/publications/CIMO-Guide/Prelim_2018_ed/8_I_9_en_MR_tc.pdf), so
  MOR = -ln(0.05) / sigma = **3.0 / sigma** [D]. Koschmieder's classic 2 % threshold gives 3.912 / sigma [R]
  (https://calculatorhub.com/tools/visibility-fog-calculator/).
- Koschmieder fits *identification* of objects, not necessarily *detection* at short range where objects subtend
  large angles [R] (https://journals.ametsoc.org/view/journals/atsc/73/11/jas-d-16-0102.1.pdf).
- Bevy 0.20's `FogFalloff::from_visibility` uses a "revised" **5 % contrast threshold**
  (`REVISED_KOSCHMIEDER_CONTRAST_THRESHOLD = 0.05`) [R, `bevy_pbr 0.20.1/src/fog.rs`,
  https://docs.rs/bevy/0.20.1/bevy/pbr/enum.FogFalloff.html], i.e. the same 3.0 / sigma as MOR.

### 3.2 Visibility presets [T, categories from 3.1]

| Weather | MOR | sigma (1/m) = 3 / MOR | What the player sees in the 1.5 km valley |
|---|---|---|---|
| Clear (haze only) | 20 km | 0.00015 | whole valley, peaks sharp |
| Mist | 2 km | 0.0015 | far ridge softened |
| Fog | 600 m | 0.005 | dam from home base barely visible (~700 m) |
| Thick fog | 200 m | 0.015 | landmarks gone; navigate by paths and sound |
| Dense fog bank | 60 m | 0.05 | localized in the river corridor at dawn |
| Heavy rain (~40 mm/h) | ~1-2 km | 0.002-0.003 | visibility falls exponentially with short-term rain rate [R qualitative] (https://en.cnki.com.cn/Article_en/CJFDTotal-GDCX201505011.htm); exact values to fit from https://journals.ametsoc.org/view/journals/apme/49/1/2009jamc1927.1.xml |

### 3.3 Rain and hearing [R + T]

For heavy rain the A-weighted noise level grows with the logarithm of rain intensity [R]
(http://shuailulab.com/publication/2016-rain-noise-lightweight-roofs.html); standard test rains are 15 mm/h "intense"
and 40 mm/h "heavy" [R]
(https://livrepository.liverpool.ac.uk/3103798/1/Hopkins%20%26%20Yu%20Rain%20noise%20AC2020%20Paper%20v0_1.pdf), and
IEC 60721-2-2 calls < 16 mm/h "heavy" and < 50 mm/h "very heavy" [R]
(https://doi.org/10.1016/j.apacoust.2020.107636). In MGS V community measurements, walking is heard at 10 m in clear
weather and 5 m in rain [R, fan-measured] (https://mgsforums.com/a-complete-guide-to-enemy-hearing-distances-in-met-t51625.html).
Ambient presets for doc 08's hearing rule [T]: calm night 25 dB(A), calm day 35, windy day 45, light rain
(2 mm/h) 42, moderate (8 mm/h) 50, heavy (40 mm/h) 57, storm 62. Each +6 dB halves every hearing range.

### For this game

1. Make `weather.ron` author **MOR in metres** per weather state and derive sigma = 3 / MOR; feed the same sigma to
   the renderer (`FogFalloff::from_visibility(MOR)`) and to perception (doc 08: weather term = e^(-sigma d) /
   e^(-sigma d_ref)), so "what you see is what they see".
2. Fog is local, not global: allow per-zone fog multipliers (river corridor x3 at dawn, peaks x2 in cloud) through
   the zone data in `region.ron` [T].
3. Rain feeds both the ambient masker (3.3) and a perception visibility term (3.2), plus wetness (1.3).
4. In thick fog, raise landmark audio (waterfall, dam hum) by 3 dB and lengthen their attenuation so players can
   navigate by ear (doc 09 section 2) [T].

---

## 4. Day and night animal activity

### 4.1 Evidence

- **White-tailed deer**: diel activity peaks **at sunset and just after sunrise**; activity is maximal at **6-16 C**
  and lower when hotter or colder; deer use **closed vegetation by day and open habitats at dusk, night and dawn**;
  activity drops even with slight snow [R] (https://experts.nau.edu/en/publications/factors-influencing-white-tailed-deer-activity-patterns-and-habit/).
  GPS-collared suburban deer show bouts of speed and activity shortly after sunrise and sunset [R]
  (https://link.springer.com/article/10.1007/s11252-022-01270-3); movements peak at dusk in summer and winter [R]
  (https://cdnsciencepub.com/doi/full/10.1139/cjz-2012-0297).
- Cervids are crepuscular with eyes tuned to low light; **mule deer avoid forest groves in windy conditions** [R]
  (https://pmc.ncbi.nlm.nih.gov/articles/PMC10854973/). Brighter moonlight shortens roe deer alert distance [R]
  (https://hdl.handle.net/11250/3137107).
- **Songbirds**: dawn song starts in order of eye size (large-eyed species first, at lower light) [R]
  (https://doi.org/10.1098/rspb.2001.1941); rain delays dawn onset and advances dusk cessation [R]
  (https://research.rug.nl/en/publications/artificial-night-lighting-rather-than-traffic-noise-affects-the-d/).
- **Butterflies** need body temperatures of **30-40 C** to fly, reached by basking in sun; intermittent cloud "can
  rapidly reduce ... flight activity to zero" [R] (https://doi.org/10.2307/1939973); low light alone stops flight [R]
  (https://doi.org/10.3733/hilg.v28n19p569).
- **Crickets**: chirp rate follows air temperature (Dolbear's law) [R] (https://en.wikipedia.org/wiki/Dolbear%27s_law).

### 4.2 Activity schedule for Verdant Valley [T, shaped by 4.1]

| Species | Peak | Low | Weather modifiers | Where |
|---|---|---|---|---|
| Deer | sunrise -0.5 h to +1.5 h; sunset -1 h to +1 h | midday (bedded in forest), deep night (sparse) | strong wind: leave groves for lee slopes; heavy rain: shelter under canopy; bright moon: shorter alert distance | meadow and forest edges at dusk/dawn, mixed forest by day |
| Songbirds | dawn chorus (sun -8 to +10 deg), lighter at dusk | night (silent) | rain: delay chorus 20 min, mute daytime song | forests, bridge, village |
| Hawk | late morning to afternoon (thermals) | dawn, night, rain | no soaring in rain or wind > 12 m/s | east ridge, meadow |
| Butterflies | sun > 20 deg and clear/partly cloudy | any overcast, night | cloud passing: land within ~10 s | meadow, wildflowers |
| Fish (visible rises) | dawn and dusk | midday sun | after rain: more activity near the inflow | river, lake |
| Crickets / insects | night, warm | cold nights, rain | chirp rate from temperature | meadow, village |
| Owl | full night | day | silent in heavy rain | pine forest |

### For this game

1. A pure `activity(species, sun_elevation, hour, temp, weather) -> 0..1` in `sdk/world` (data in a `fauna.ron`
   inside each region manifest), used as a utility consideration (doc 08 section 4) and as a spawn weight.
2. Spawn and despawn creatures around the player from these weights (near-player population only, as
   `05_living_world.md` asks), re-evaluated on `DayPhaseChanged`, `WeatherChanged` and `WindChanged` facts that
   already exist.
3. Behaviour beats that sell the cycle: deer crossing the meadow at dusk, birds lifting off the dam at sunrise,
   butterflies landing when a cloud passes; each is a utility option, not a script.
4. The world clock (40 game-minutes per day suggested in `05_living_world.md`) means dawn lasts about 1.7 real
   minutes per game hour; keep each peak at least 2 game hours wide so players actually see it [D/T].

---

## 5. Plants in the wind

### 5.1 Measured behaviour

- A tree's fundamental sway frequency f0 scales with **DBH / H^2** (stem diameter over height squared); the cantilever
  fit is good for conifers (adjusted R^2 0.77) and poor for broadleaf trees (0.09-0.45); a simulated sycamore sways at
  **0.26 Hz**; f0 rises ~19 % in winter without leaves; damping ratio was **8.6 % in summer vs 3.9 % in winter**, so
  leaves supply about half the damping [R] (https://pmc.ncbi.nlm.nih.gov/articles/PMC6597771/).
- Internal damping is typically < 0.05; external damping is mostly aerodynamic drag on foliage (nonlinear with wind
  speed) and crown contact [R] (https://napier-repository.worktribe.com/output/259422/natural-sway-frequencies-and-damping-ratios-of-trees-concepts-review-and-synthesis-of-previous-studies).
  Unpruned Douglas-fir damping ranged from 8 % to almost critical [R]
  (https://link.springer.com/article/10.1007/s00468-004-0387-y).
- Crop canopies ("honami" waves): the waving frequency **locks in near the plants' own natural frequency**, and
  measured wind frequencies over waving wheat match the wheat's free-vibration frequency [R]
  (https://yakari.polytechnique.fr/Django-pub/documents/py2006rp-1pp.pdf). Visible waves travel across grass with the
  gusts.

### 5.2 How shipped games animate it

- Crysis: **main bending** of the whole plant along the wind vector, scaled by height, plus **detail bending** of
  leaves driven by vertex colours (red = leaf-edge stiffness, green = per-leaf phase, blue = overall leaf stiffness),
  using cheap triangle waves instead of sines; wind sources sum per instance like lights, each instance has a
  stiffness, and wind strength is damped over time [R]
  (https://developer.nvidia.com/gpugems/gpugems3/part-iii-rendering/chapter-16-vegetation-procedural-animation-and-shading-crysis).
- Ghost of Tsushima: considers just over 1 million blades and renders ~83,000, each animated by wind, in ~2.5 ms;
  blades are cubic Bezier curves (15 vertices high LOD, 7 low); one 2D Perlin-noise wind field is shared by CPU and
  GPU, and the wind itself guides the player [R] (https://www.youtube.com/watch?v=Ibe1JBF5i5Y,
  https://archive.thedatadungeon.com/ghost_of_tsushima_2020/documents/gdc_2021/gdc_2021_procedural_grass_in_got.pdf).

### 5.3 Frequencies and amplitudes [T, anchored on 5.1]

| Plant | Main sway f0 | Damping ratio | Detail flutter | Max tip deflection at 15 m/s |
|---|---|---|---|---|
| Spruce / pine, 20-30 m | 0.2-0.35 Hz (pines lower than spruce at equal size) | 0.05-0.10 | needles barely | 2-3 % of height |
| Birch / oak, 15-25 m, in leaf | 0.25-0.45 Hz; +19 % leaf-off | 0.09 in leaf, 0.04 leaf-off | leaves 3-6 Hz | 3-4 % of height |
| Saplings, shrubs 2-4 m | 0.8-1.5 Hz | 0.10 | 4-8 Hz | 10 % |
| Ferns, tall flowers | 1-2 Hz | 0.15 | 5-10 Hz | 15 % |
| Meadow grass 0.4-0.8 m | 1.5-3 Hz, waves lock to it | 0.2 | none | 30 deg bend |

Amplitude follows drag, ~v^2, at low speed [D from 2.1's drag law]; cap it so trees never look rubbery, and let
gusts travel across meadows as visible waves at the wind speed.

### For this game

1. `sdk/foliage` (planned stub) gets one **wind field**: mean `WindState` + a scrolling 2D noise for gusts, sampled by
   grass, trees, the cape cloth, particles and audio (doc 09 leaf bed) from the same function, CPU and GPU (GoT).
2. Per-species `f0`, damping and stiffness in a `foliage.ron`; main sway as a damped oscillator per instance driven
   by the field (not a free sine), so gusts start and stop with inertia; detail flutter from vertex colours (Crysis
   channels) authored in the asset pipeline.
3. Grass: blades bend by the field with frequency 1.5-3 Hz so meadow waves read as honami; budget ~2 ms GPU like GoT
   at the target hardware, measured with the perf harness.
4. Seasons are out of scope, but a "leaf-off" flag costs nothing: +19 % f0, half damping (5.1).

---

## 6. World pacing: density and dynamic events

### 6.1 What designers use

- **The Witcher 3 "40 seconds rule"**: developers said they aimed for the player to stumble on something interesting
  every 40 s of exploration; a later study found the rule exists but depends heavily on playstyle and movement speed
  [R] (https://uu.diva-portal.org/smash/get/diva2:1569059/FULLTEXT01.pdf).
- **Skyrim** (~37 km^2) keeps content "about at maximum ~60 seconds away" (a designer's blog analysis) [R]
  (https://www.gamedeveloper.com/design/the-importance-of-content-spacing-and-level-design-in-free-roam-games-).
- **POI diversity rule** (Skobelev 2023): at least **three points of interest on the horizon**, offering different
  experiences; a 2024 analysis of BotW, RDR2 and Skyrim (screenshots every 30 s along a route) found it largely
  present [R] (https://urn.kb.se/resolve?urn=urn%3Anbn%3Ase%3Auu%3Adiva-531431).
- **Breath of the Wild**: heatmaps showed players concentrated on a few paths; the team built "gravity" around
  landmarks and used **triangles** (hills that hide what is behind and offer a choice of over or around) to disperse
  routes, and avoided critical paths that show the goal all the way [R]
  (https://www.blog.radiator.debacle.us/2017/10/open-world-level-design-spatial.html,
  https://www.polygon.com/2017/10/3/16412614/legend-of-zelda-breath-of-the-wild-development-game-design/).
- **Ghost of Tsushima**: wind, birds and foxes lead players to content instead of waypoints [R]
  (https://gdcvault.com/play/1027399/Exploration-in-Ghost-of-Tsushima).
- Size is better measured in **travel time** than km^2; even POI spacing = sqrt(area / POI count), and a route
  detour factor of ~1.25 converts straight lines to paths [R] (https://www.numivo.org/tools/open-world-travel-time).

### 6.2 Verdant Valley in numbers [D]

- Area 1.536^2 = **2.36 km^2**; corner-to-corner 2.17 km, x 1.25 detour = 2.72 km: **11.3 min at walk (4.0 m/s),
  6.0 min at sprint (7.5 m/s)**.
- 40 s of travel = 160 m of path at walk (128 m straight) or 300 m at sprint (240 m straight).
- Grid count for one beat per 40 s: at walk 2.36e6 / 128^2 = **~144 beats**; at sprint 2.36e6 / 240^2 = **~41**.
- A 40-minute day (suggested in `05_living_world.md`) is ~3.5 corner-to-corner walks: a full day/night cycle fits a
  normal session.

### 6.3 Proposed hierarchy [T]

| Tier | Spacing | Count in the valley | Examples (from `03_first_region_verdant_valley.md`) |
|---|---|---|---|
| Landmarks (visible from most of the valley) | n/a | 4-5 | dam, waterfall, fire-lookout tower, peaks, east ridge |
| Major sites | 2-4 min walking (500-900 m) | 6-8 | dam, home base, village outpost, lookout, mine entrance, waterfall basin, stone bridge |
| Minor POIs | 30-45 s (120-180 m) | 60-90 | viewpoints, chemistry spots, ruins, NPC work spots, resource clusters, puzzles |
| Micro beats | 10-15 s (40-60 m) | 300+ (mostly systemic) | single resource nodes, wildlife, collectibles, sound vignettes |
| Dynamic events | one per 3-5 min of free roam | systemic | fog bank rolling up the river at dawn, deer herd crossing at dusk, hawk dive, river surge after heavy rain, rainbow after a shower, an engineer asking for help |

### For this game

1. Lay out minor POIs so that from any path point at least **three different-type POIs** are visible (Skobelev); add a
   `terrain_bake` / dev check that samples path points every 30 m and counts POIs in view (raycast to each POI
   within 600 m) and prints the gaps.
2. Budget by time, not area: test with the perf/auto-walk harness (`SENTINEL_AUTOWALK`) along authored routes and log
   seconds between POI entries; target a median of 30-45 s at walk.
3. Use the triangle rule in terrain: hills and rock outcrops that hide the next site; never a straight sightline from
   the valley mouth to the dam along the road (the road already switchbacks the last 60 m).
4. Dynamic events are utility-picked by a region "director" that reads the clock, weather and the time since the last
   event (cooldown 3-5 min, never two in view), sent as facts so audio, VFX and AI react; they reuse the creature and
   weather systems instead of scripts.
5. Guide with the world, GoT-style: birds and the wind field (section 5) can bias toward undiscovered POIs when the
   player has been idle-wandering for > 2 min [T].

---

## References (inline above; main ones listed)

- Slip probability vs available friction: https://www.jniosh.johas.go.jp/en/publication/doc/ICFPP42.pdf
- Surface friction table: https://www.nature.com/articles/s41598-025-34956-7/tables/1
- Wind on people (extended Beaufort): http://simba.ara.bme.hu/oktatas/tantargy/NEPTUN/BMEGEATMW09/2012-2013-I/ea_lecture/WIND%20COMFORT%20STUDIES.pdf ; gusts: https://web.mit.edu/parmstr/Public/NRCan/CanBldgDigests/cbd174_e.html
- Fog definition: https://cloudatlas.wmo.int/en/fog-compared-with-mist.html ; MOR: WMO CIMO guide ch. 9 (URL above)
- Deer activity: https://experts.nau.edu/en/publications/factors-influencing-white-tailed-deer-activity-patterns-and-habit/
- Tree sway: https://pmc.ncbi.nlm.nih.gov/articles/PMC6597771/
- Crysis vegetation: https://developer.nvidia.com/gpugems/gpugems3/part-iii-rendering/chapter-16-vegetation-procedural-animation-and-shading-crysis
- Ghost of Tsushima grass: https://www.youtube.com/watch?v=Ibe1JBF5i5Y
- Witcher 3 40-second rule study: https://uu.diva-portal.org/smash/get/diva2:1569059/FULLTEXT01.pdf
