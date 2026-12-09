# 09 - Spatial audio and the soundscape of the living world

Research input for the planned audio layer. Today `sdk/audio` is a log-only stub, Bevy's `audio` feature is OFF and
`bevy_seedling` is the planned crate (`CLAUDE.md`, Libraries). This doc covers how people localise sound, how distance,
occlusion and outdoor reverb should be rendered, how a heavy robot's footsteps and armour should sound, how ambience
follows the clock and weather, the mix budget, and what `bevy_seedling` 0.9 offers on Bevy 0.20. Perception (who
*hears* the player, gameplay ranges) is in `08_npc_perception_and_ai.md`; weather numbers (rain rates, wind speeds) in
`10_living_world_ecology_and_weather_effects.md`. Reaction-time facts already used for audio-visual sync (sound is
~30 ms faster than sight for simple reactions) are in doc 05, section 3.

Tags: **[R]** cited source (URL inline), **[D]** derived here, **[T]** tuning proposal.

---

## 1. How people localise sound

### 1.1 Cues

- **ITD** (interaural time difference): head path difference ~0.23 m at c ~340 m/s gives a **maximum natural ITD of
  ~680 microseconds**; for pure tones the phase becomes ambiguous above **~1.5 kHz** [R]
  (https://ocw.mit.edu/courses/hst-723j-neural-coding-and-perception-of-sound-spring-2005/a97104b00fd0c985c770ed1eb2bd2b02_t3_binaural.pdf).
- **ILD** (level difference): head shadow starts above ~500 Hz and is strongest above 2 kHz (same source). Duplex
  theory: ITD dominates below ~1.5 kHz, ILD above; humans are sensitive to ITD fine structure up to ~1.4 kHz [R]
  (https://pmc.ncbi.nlm.nih.gov/articles/PMC3928360/).
- **Resolution**: the minimum audible angle straight ahead is ~1 degree (about 10 microseconds of ITD); just-noticeable
  differences are ~10 microseconds ITD and 0.5-1 dB ILD; localisation is worst around 2-3 kHz [R, MIT notes]. By
  stimulus, MAA is 0.75-2 degrees for clicks, 0.9-1.5 for speech and ~3.2 for noise [R]
  (http://www.cs.cmu.edu/~lewicki/cp-s08/sound-localization1.pdf). Acuity is best at the midline and degrades toward
  the side [R, PMC3928360].
- **Front-back confusion**: ITD and ILD are identical on a "cone of confusion", so front-back reversals are common,
  especially below 2 kHz [R, MIT notes]. Spectral (pinna) cues resolve them; with **non-individualised HRTFs**
  over headphones, listeners keep good left-right accuracy but show "high rates of front-back and up-down confusions
  that increased significantly" compared with real sources [R] (https://pubmed.ncbi.nlm.nih.gov/8354753/).
  Head tracking, reverberation and individual HRTFs each had significant effects on reversal rates and
  externalisation [R] (https://ntrs.nasa.gov/citations/20040088419).

### 1.2 What that means for a third-person game

- The camera is the player's "head tracker": turning the camera moves sources across the ears, which is the most
  effective way to resolve front-back ambiguity [D, from Begault et al. above].
- Third-person convention: **pan from the camera, attenuate from the player character** [R]
  (https://alessandrofama.com/tutorials/wwise/unity/third-person-listener); Wwise exposes this as a separate "distance
  probe" for the listener [R]
  (https://www.audiokinetic.com/library/2025.1.3_9037/?id=namespace_a_k_1_1_sound_engine_a33b1e3641f5845fb2149c3088ad2214a.html).
  With a 1.8-6 m orbit (doc `CLAUDE.md`, Camera), attenuating from the camera would make the Sentinel's own footsteps
  vary by up to 20 log10(6/1.8) = **10.5 dB** as the player zooms [D].
- Firewheel's `SpatialBasicNode` "does not make use of any fancy binaural algorithms ... just applies basic panning
  and filtering", and its offset vector makes "no distinction between -y, +y, -z, and +z" (so no front/back cue at all)
  [R] (https://docs.rs/crate/firewheel-nodes/latest/source/src/spatial_basic.rs, read from the 0.15.0 source). Its
  default `panning_threshold` is 0.6 so a hard-panned sound never fully leaves one ear (same source).

### For this game

1. One `SpatialListener3D` on the game camera for **direction**, and per-emitter distance computed from the
   **player** (feed the node an offset whose direction comes from the camera and whose length comes from the player).
2. Add a cheap **rear cue** for speaker users: a gentle low-pass (e.g. 8 kHz at 180 degrees behind the camera,
   fading to none at +/-90 degrees) because the basic node has no front/back cue [T].
3. Offer the `HrtfNode` (seedling `hrtf` feature, section 7) as a "Headphones (3D)" option; keep stereo panning as the
   default since non-individual HRTFs raise front-back confusion for some listeners [R, Wenzel].
4. Keep `panning_threshold` around 0.6-0.7 for one-shots and 0.4 for loud continuous beds (waterfall, dam) so one ear
   is never fatigued [T].

---

## 2. Distance cues

### 2.1 Physics

- **Level**: free-field spreading loses 6 dB per doubling of distance [R]
  (https://www.fs.usda.gov/t-d/programs/im/sound_measure/helo_appendix5.shtml).
- **Air absorption** grows with frequency: at 20 C and 50 % RH about **5 dB/km at 1 kHz and 160 dB/km at 10 kHz**;
  "distant thunder is a rumble, not a crack" [R] (https://dougjam.github.io/demos/atmospheric-absorption/, ISO 9613-1
  model). Measured coefficients at 4 kHz are 24-109 dB/km depending on temperature and humidity [R, USDA FS table].
- **Direct-to-reverberant ratio** and level are the primary distance cues, weighted differently by source type and
  angle [R] (https://pubs.aip.org/asa/jasa/article-abstract/111/4/1832/547181/Assessing-auditory-distance-perception-using);
  the primary cues overall are level, reverberation and spectrum [R] (https://pmc.ncbi.nlm.nih.gov/articles/PMC4744263/).
- **Perceived distance is compressed**: a compressive power function, so listeners systematically underestimate far
  sources [R] (https://resolver.tno.nl/uuid:0258e01b-1126-4289-8d8b-b9cc394c55d8).

### 2.2 Where the physical low-pass cut-off sits [D]

Taking "10 dB of extra loss" as the audible roll-off point: 10 kHz reaches it at 10 / 0.16 = **~60 m**, 4 kHz
(~27 dB/km at 50 % RH) at **~370 m**, 2 kHz (~10-12 dB/km) at **~900 m**. So physically a source 60 m away has lost
its "air", and one across the 1.5 km valley keeps little above 2 kHz.

### 2.3 Engine defaults vs the valley

- Firewheel `DistanceAttenuation` defaults: `DistanceModel::Inverse`, `reference_distance` 5 m, `max_distance` 200 m,
  `distance_muffle_factor` 1.9, `max_muffle_distance` 200 m, `max_distance_muffle_cutoff_hz` **20 Hz** [R]
  (https://docs.rs/firewheel/latest/firewheel/dsp/distance_attenuation/struct.DistanceAttenuation.html).
- bevy_seedling's default spatial scale halves amplitude at 10 units and again per doubling (-6 dB at 10 m, -24 dB
  at 80 m), "a good default" when one unit is one metre [R, crate source `src/spatial.rs`,
  https://docs.rs/bevy_seedling/latest/bevy_seedling/spatial/index.html].

Muffling to 20 Hz at 200 m is far stronger than air (2.2): at 200 m real air still passes 4 kHz with only ~5 dB loss
[D]. With a 1.5 km valley and a dam that must be heard from the home base (~700 m), the defaults would silence the
region's hero sound.

### For this game

1. Per-category attenuation presets in an `audio.ron` (embedded, validated like the other configs) [T]:
   footsteps/foley ref 2 m, max 60 m; creatures ref 3 m, max 150 m; machines (turbines, pumps) ref 10 m, max 600 m;
   **landmark beds** (waterfall, spillway, dam hum) ref 30 m, max 1,600 m, muffle to 1.5 kHz at max.
2. Drive the muffle cut-off from air physics rather than the default curve: cutoff(d) ~ 20 kHz at <20 m, 10 kHz at
   60 m, 4 kHz at 370 m, 2 kHz at 900 m (2.2), scaled by humidity from the weather state (wet air absorbs less at high
   frequency in the table) [D/T].
3. Add a distance-dependent **reverb send** (more wet, less dry with distance) so DRR carries distance as well as level
   [R, Zahorik 2002].
4. Because people underestimate far sources, landmark beds can be ~3 dB louder than physics without reading as
   "near" [D from the compressive function; amount T].

---

## 3. Occlusion, obstruction and diffraction

### 3.1 Definitions used in middleware

Wwise drivers: **obstruction** = no direct line of sight but sound reaches around (hiding behind cover);
**occlusion** = no unobstructed path at all (listening through a door); plus **diffraction** (bending around edges)
and **transmission** (through objects) [R] (https://ndahn.github.io/yonder/wwise/game_syncs/). Diffraction depends on
wavelength vs obstacle size: low frequencies spread around corners more than high ones, "why voices sound somewhat
dull when heard from next room" [R]
(https://www.audiokinetic.com/en/community/blog/a-wwise-approach-to-spatial-audio-part-2-diffraction/).

### 3.2 Outdoors

- Terrain ridges and the dam are the big occluders; trees are mostly scatterers.
- Forest excess attenuation (Hoover): A_f = 0.01 x r x f^(1/3) dB [R]
  (https://strutt.arup.com/help/Environmental_Noise/EnviroFoliageAtten.htm): at 1 kHz 0.1 dB/m, at 8 kHz 0.2 dB/m [D].
  ISO 9613-2's foliage model underestimates attenuation at long distances [R]
  (https://www.ingentaconnect.com/content/10.3397/IN_2023_0659).

### For this game

1. One Rapier ray per audible emitter per 100-200 ms (time-sliced like perception, doc 08 section 5.2) from emitter
   to listener against terrain and structures (collision group shared with `SIGHT_BLOCKER` from doc 08, plus
   building interiors).
2. Map the result to `SpatialBasicNode.muffle_cutoff_hz` and volume [T]: clear 20 kHz / 0 dB; obstructed by a ridge
   or wall edge (ray blocked, but a second ray from 3 m above the emitter is clear) 2.5 kHz / -6 dB; fully occluded
   800 Hz / -15 dB. Smooth changes over ~150 ms (Firewheel parameters are smoothed).
3. Forest: integrate the ray's length inside forest zones (zone data already exists in region manifests) and apply the
   Hoover term as extra volume loss + a lower cut-off.
4. Interiors of the dam / turbine hall: portals (doors, tunnel mouths) as virtual emitter positions, the Wwise
   approach (diffraction via portal) [R, Wwise diffraction blog], once the interiors exist.

---

## 4. Reverb in an outdoor valley

### 4.1 Measured outdoor acoustics

- Forest: subsequent reverberation time **Tsub = 1.66 s at 500 Hz**, IACC 0.44 at 1 kHz, 40 m from the source [R]
  (https://pubs.aip.org/asa/jasa/article-abstract/104/3/1491/554662/Orthogonal-acoustical-factors-of-sound-fields-in-a).
- A single tree in leaf: RT20 up to **0.28 s at 4 kHz**; leaves add ~0.08 s at 4 kHz; RT20 scales with crown size [R]
  (https://doi.org/10.1121/1.4808175).
- Denser forests show much slower reverberant decay; between 1 and 3 kHz reverberation varies little with distance;
  attenuation grows with frequency and distance [R]
  (https://pubs.aip.org/asa/jasa/article-abstract/115/1/402/546894/Reverberation-and-frequency-attenuation-in-forests).

### 4.2 Discrete echoes [D]

A reflecting face at distance d returns an echo after t = 2d / 343 s: a cliff 170 m away gives a **1.0 s** echo, the
dam face seen from 700 m a **4.1 s** echo; anything under ~17 m (t < 0.1 s) fuses into the direct sound. Valley walls
therefore produce audible, separated slap-backs, not a smooth tail, for loud impulsive sounds (landings, metal hits,
a future weapon).

### 4.3 Zone presets [T, anchored on 4.1]

| Zone | Late reverb | Early / echo | Wet level |
|---|---|---|---|
| Meadow, boulder field | 0.3 s, dark | none | -24 dB |
| Mixed forest | 1.2-1.7 s diffuse, darker above 4 kHz | none | -14 dB |
| Pine forest + cliffs | 1.5 s + one cliff echo | 0.4-1.2 s slap from nearest cliff | -12 dB |
| River corridor | 0.6 s, masked by water | none | -18 dB |
| Dam crest | 0.8 s | 2-4 s echo off the far valley wall for impulses only | -14 dB |
| Turbine hall interior | 3-4 s | strong early reflections | -6 dB |

### For this game

1. Two shared reverb buses (`FreeverbNode`) reached by **sends**: "outdoor" (preset morphs by zone) and "interior";
   do not put a reverb per emitter [T].
2. Zone presets live in `region.ron` zones (the manifest already has zones) and cross-fade over ~2 s when the player
   moves between zones.
3. Echoes: for impulsive sounds above a loudness threshold, cast 4-8 horizontal rays, take the nearest hit beyond
   20 m, and schedule a delayed, filtered copy at 2d / 343 s (seedling's audio clock / `AudioEvents` scheduling,
   section 7) [D/T].
4. `ConvolutionNode` (section 7) is the upgrade path for the turbine hall once an impulse response exists.

---

## 5. Footsteps and armour foley for a heavy robot

### 5.1 What carries "heavy"

- Footstep sound has a **normal-force band below ~500 Hz** and a **friction band above 1 kHz** [R]
  (https://www.sto.nato.int/publications/STO%20Meeting%20Proceedings/RTO-MP-SET-107/MP-SET-107-09.pdf). Mass and
  impact live in the low band; surface texture in the high band [D].
- Listeners estimate an impacting object's size from its sound, but their estimate is biased by the size of what it
  hits (balls judged larger on larger plates) [R] (https://link.springer.com/article/10.3758/BF03206491), and they
  integrate **both amplitude and frequency** cues [R] (https://www.sciencedirect.com/science/article/pii/S0001691813000449).
  So the surface's resonance (deck plate vs soil) is part of how heavy the Sentinel sounds [D].
- A standard mech-footstep recipe: **onset = heel, body = toe, thump = weight, tail = hydraulics and synthetic
  sweeteners** [R] (https://krotos.studio/blog/create-robot-footstep-sound-effects-using-weaponiser); big robots need
  added low-frequency layers while redundant high frequencies are cut [R]
  (https://www.krotosaudio.com/robot-movement-sound-effects/).
- Mech games fight for the low end: "the mech itself with the footsteps and engines carry a lot of energy in the
  low/low mid frequency range", competing with weapons and explosions [R]
  (https://www.mw5mercs.com/news/2025/04/147-flash-storm-frequencies-audio-in-mechwarrior-5-clans).

### 5.2 Layer plan [T]

| Layer | Band | Driven by |
|---|---|---|
| Heel transient (metal) | 2-8 kHz | always; same for all surfaces, lightly pitched by speed |
| Surface (friction) | 1-10 kHz | terrain splat layer under the foot (grass, gravel, rock, moss, mud, metal grating, wood, shallow water) |
| Weight thump | 40-250 Hz | impact speed (walk < sprint < landing); high-passed below 35 Hz |
| Surface resonance | 100-800 Hz | only on hollow surfaces (dam grating, bridge, wooden deck) |
| Servo / hydraulic tail | 300 Hz-3 kHz | knee joint angular speed from the rig followers; skip on every other step at walk |
| Armour rattle | 1-6 kHz | body vertical acceleration; plates (doc 07) clink on landings and stops |
| Wet layer | 2-12 kHz | `WeatherBlend` wetness (doc 10): splashy variants on all surfaces |

### For this game

1. Trigger from the **footstep event clips** the rig already has (`sdk/animation/sentinel.rs`), not from a timer, and
   send the same contact as `NoiseEmitted` for perception (doc 08) so sound and AI agree.
2. Surface = the dominant splat layer at the contact point (terrain material weights are already computed in the
   terrain shader data; expose a CPU-side sample in `TerrainQuery`), or a `SurfaceKind` component on structure
   colliders.
3. 6-8 variants per surface x layer, random without immediate repeat, +/-3 % pitch (seedling `RandomPitch`, `rand`
   feature) and +/-1.5 dB [T].
4. Keep the weight thump in the **player's own** mix 3-4 dB lower than physics during long walks (fatigue) and full on
   landings; high-pass everything at 35 Hz to save headroom [T].
5. Mix rule for future combat: duck the Sentinel's thump 3 dB while weapons fire, never the heel transient (it carries
   timing).

---

## 6. Adaptive ambience by time of day and weather

### 6.1 Biological and physical drivers

- **Dawn chorus order**: songbirds with larger eyes start singing at lower light levels, i.e. earlier [R]
  (https://doi.org/10.1098/rspb.2001.1941). Artificial light advances dawn song by **10-20 min**; **rain delays the
  onset at dawn and advances the cessation at dusk** [R]
  (https://research.rug.nl/en/publications/artificial-night-lighting-rather-than-traffic-noise-affects-the-d/).
- **Crickets** (snowy tree cricket) chirp faster when warmer: T_F = 50 + (N_60 - 40) / 4 (Dolbear) [R]
  (https://en.wikipedia.org/wiki/Dolbear%27s_law), so N_60 = 4 (T_F - 50) + 40: 60 chirps/min at 55 F (13 C),
  120 at 70 F (21 C) [D].
- **Wind**: more than half of forest ambient level variance is predicted by wind speed [R]
  (https://doi.org/10.1121/1.2029139); at 2-5 m/s, leaf rustle is well above microphone wind noise [R]
  (https://doi.org/10.3397/1.3371961). Leaf noise is broadband 100 Hz-1 kHz with species differences above 1 kHz, and
  its level correlates with wind speed [R] (https://www.jstage.jst.go.jp/article/souonseigyo1977/24/4/24_4_268/_pdf).
- **Rain**: for heavy rain the A-weighted level is proportional to the logarithm of rain intensity [R]
  (http://shuailulab.com/publication/2016-rain-noise-lightweight-roofs.html). Test standards use "intense" 15 mm/h and
  "heavy" 40 mm/h rain with 2 mm and 5 mm drops [R]
  (https://livrepository.liverpool.ac.uk/3103798/1/Hopkins%20%26%20Yu%20Rain%20noise%20AC2020%20Paper%20v0_1.pdf).

### 6.2 Layer schedule [T]

| Layer | Active | Level driver |
|---|---|---|
| Dawn chorus | sun elevation -8 to +10 degrees, delayed 20 min if raining | species start staggered by light (big-eyed first) |
| Daytime birds (sparse) | +10 degrees to sunset | -6 dB under cloud, off in heavy rain |
| Insects / crickets | night, temperature > 10 C | chirp rate from Dolbear |
| Owl / night calls | sun < -6 degrees | one call every 30-90 s |
| Leaf wind bed (per forest type) | always | gain = a + b x log(wind speed), pine "hiss" brighter than broadleaf |
| Rain bed | rain > 0 | gain ~ 10 log10(rate) + c, plus surface-specific drips near structures |
| River | always | +3 dB for 6 h after heavy rain (environment doc: "river louder after rain") |
| Thunder | storm | delay = distance / 343 m/s after the flash; air absorption removes highs (2.1) |

### For this game

1. Drive every bed from existing state: `SunSample` / `SunState` (elevation), `WeatherBlend` (rain, cloud, wetness),
   `WindState`, `WorldClock`; no ambience logic reads wall-clock time.
2. Use **spot emitters** around the listener (random positions 15-60 m, on trees) for birds and insects instead of
   stereo loops, so turning the camera reveals direction [T].
3. Thunder: schedule with the audio clock at d / 343 s after the lightning flash; low-pass by distance (2.2).
4. Keep the bed set small (5-7 loops) and cross-fade over 10-30 s; weather already blends smoothly over minutes.

---

## 7. Mix budget, loudness and what `bevy_seedling` gives

### 7.1 Budgets and priorities

- FMOD's model: many "virtual" channels, only the loudest/highest-priority are "real"; default real (software)
  channels **64**; virtualised by audibility (priority, volume, distance, occlusion) [R]
  (https://www.fmod.com/docs/2.04/api/managing-resources-in-the-core-api.html,
  https://www.fmod.com/docs/2.04/unreal/settings.html).
- **HDR audio** (Battlefield: Bad Company): author loudness in dB SPL from real measurements, measure each sound at the
  listener, and move a "window" (MinTop, Size, ReleaseTime) with the loudest sound so quiet sounds drop out when loud
  ones play; "every sound is important, but not at the same time" [R] (https://slideum.com/doc/4413551/gdc-2009,
  slides of https://www.gdcvault.com/play/1474/How-High-Dynamic-Range-Audio).
- Ducking example: an announcer bus ducking SFX and music by **-4 dB with 0.3 s fades** [R]
  (https://gameaudioresource.com/2019/08/24/chapter-15-a-adviser-map-intro/); Audiokinetic recommends side-chaining
  (meter -> RTPC) over fixed auto-ducking for flexibility [R]
  (https://www.audiokinetic.com/qa/350/changing-audio-bus-auto-ducking-settings-at-a-runtime).

### 7.2 Loudness targets

Sony ASWG-R001: **-24 LUFS +/-2** integrated on console, **-18 LUFS +/-2** on portable, true peak <= **-1 dBTP**,
loudness range <= **20 LU**, measured over **>= 30 min** of representative play [R]
(https://randycoppinger.com/2013/10/18/loudness-in-interactive-sound-at-sony/,
https://gameaudiopodcast.com/ASWG-R001.pdf). Audiokinetic restates the same targets as of 2024 and recommends a safety
limiter at -1 to -2 dBFS [R] (https://www.audiokinetic.com/zh/community/blog/mastering-a-game-with-wwise-part1/).

### 7.3 `bevy_seedling` 0.9 on Bevy 0.20 (checked 2026-12-09)

- Version table: **Bevy 0.20 -> bevy_seedling 0.9**; built on Firewheel 0.15; MSRV 1.95 (the project pins 1.97.1);
  requires Bevy's `audio` feature disabled (already the case here) [R]
  (https://github.com/CorvusPrudens/bevy_seedling/, https://crates.io/crates/bevy_seedling).
- Playback: `SamplePlayer` entities; **sampler pools** (`SamplerPool` with a `PoolLabel`) are the mechanism for
  playing many sounds; per-pool effects via `sample_effects!`, e.g. a `SpatialBasicNode` per sampler; samples wait
  for a free sampler and give up after their `SampleQueueLifetime` [R]
  (https://docs.rs/bevy_seedling/latest/bevy_seedling/pool/struct.SamplerPool.html). Dynamic pools default to
  `DefaultPoolSize(4..=32)`; a `SamplePriority` component exists [R, crate source `src/pool/mod.rs`, `src/pool/queue.rs`].
- Graph and routing: sends (`SendNode`), a `MainBus`, `AudioEvents` scheduling on an audio DSP clock [R]
  (https://docs.rs/bevy_seedling/latest/bevy_seedling/).
- Spatial: `SpatialListener2D/3D`, `SpatialScale`, `DefaultSpatialScale` [R]
  (https://docs.rs/bevy_seedling/latest/bevy_seedling/spatial/index.html); `SpatialBasicNode` (pan + distance gain +
  distance muffle + manual `muffle_cutoff_hz`), `ItdNode` (interaural time difference "on the order of half a
  millisecond"), `HrtfNode` (IRCAM HRIR data, `hrtf` feature) [R, crate sources
  `firewheel-nodes 0.15.0/src/spatial_basic.rs`, `bevy_seedling 0.9.0/src/nodes/itd`, `firewheel-ircam-hrtf 0.6.0`].
- Effects and analysis: `FreeverbNode`, `ConvolutionNode`, `SvfNode`, `FastLowpassNode` / `FastHighpassNode` /
  `FastBandpassNode`, `VolumeNode`, `VolumePanNode`, `MixNode`, `PeakMeterNode`, `FastRmsNode`, white / pink noise
  generators (Firewheel); `LimiterNode` ("configurable lookahead, attack and release") and `LoudnessNode` (LUFS
  analyser, `loudness` feature) in seedling [R, crate sources listed above; feature table at
  https://docs.rs/bevy_seedling/latest/bevy_seedling/].

### For this game

1. Wrap seedling in `sdk/audio` (the only layer allowed to name it); expose `SoundCueRequested` (already a planned
   order with a STUB handler in `scene/audio`) and categories as pools: `FootstepPool` (16 fixed), `CreaturePool`
   (12), `MachinePool` (8, long-lived), `ImpactPool` (12, high priority), `UiPool` (4, non-spatial), ambience beds on
   their own players [T]. Total real voices <= ~56, under FMOD's 64 default as a sanity anchor.
2. Buses: Master <- {Music, Ambience, SFX (World, Player), UI, VO}; a `LimiterNode` on Master at -1.5 dBFS; sends to
   the two reverb buses (section 4).
3. Author every sound's **reference loudness in dB SPL at 1 m** in the cue data (HDR approach) and let one window
   decide audibility; this also feeds doc 08's `NoiseEmitted` levels from the same table.
4. Target **-24 LUFS integrated, -1 dBTP, LRA <= 20 LU** on PC/console and add a "Night mode / small speakers" option
   that compresses toward -18 LUFS (the portable target) [R targets, option T]. Use `LoudnessNode` behind a dev flag
   (`SENTINEL_AUDIO_LOUDNESS=1`) to log integrated LUFS during perf-harness runs, mirroring `perf.csv`.
5. Side-chain duck (meter -> volume) for VO and big events: music -4 dB / ambience -3 dB, 0.3 s attack, 0.8 s release
   [T anchored on 7.1].
6. Settings: master / music / SFX / ambience / VO sliders, mono downmix, "Headphones (3D)" HRTF toggle, and visual
   captions for directional sounds (bevy-a11y conventions) as a `SettingsSection` (`audio`) through the existing
   registry.

---

## References (inline above; main ones listed)

- Binaural cues: https://ocw.mit.edu/courses/hst-723j-neural-coding-and-perception-of-sound-spring-2005/a97104b00fd0c985c770ed1eb2bd2b02_t3_binaural.pdf
- Non-individual HRTFs: https://pubmed.ncbi.nlm.nih.gov/8354753/ ; head tracking and reverb: https://ntrs.nasa.gov/citations/20040088419
- Distance perception review: https://pmc.ncbi.nlm.nih.gov/articles/PMC4744263/
- Air absorption (ISO 9613-1 model): https://dougjam.github.io/demos/atmospheric-absorption/
- Forest reverberation: https://pubs.aip.org/asa/jasa/article-abstract/104/3/1491/554662/Orthogonal-acoustical-factors-of-sound-fields-in-a
- HDR audio (DICE): https://www.gdcvault.com/play/1474/How-High-Dynamic-Range-Audio
- Sony ASWG-R001: https://gameaudiopodcast.com/ASWG-R001.pdf
- bevy_seedling: https://github.com/CorvusPrudens/bevy_seedling/ ; Firewheel attenuation: https://docs.rs/firewheel/latest/firewheel/dsp/distance_attenuation/struct.DistanceAttenuation.html
