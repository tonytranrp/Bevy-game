# 08 - NPC and creature perception, awareness and AI architecture

Research input for a perception + decision layer for the creatures and NPCs of the living world
(`Design/Environment Design/05_living_world.md`: deer, birds, fish, butterflies in Verdant Valley; engineers at the
outposts; no combat yet, but the model must scale to hostile machines later). It does not repeat the human visual
field, acuity-vs-eccentricity or eye/head numbers (`02_human_vision_and_camera.md`, sections 1-2 and 8) nor reaction
times and telegraph windows (`05_balance_reaction_and_hit_response.md`, section 3). Spatial audio rendering is in
`09_spatial_audio_and_soundscape.md`; weather effects on perception inputs (fog, rain masking) are in
`10_living_world_ecology_and_weather_effects.md`.

Subject: the Sentinel, 1.857 m tall, ~0.6 m wide, 120 kg controller mass, a metal body with an emissive visor
(doc 07, section 5).

Tags as in docs 05-07: **[R]** = from a cited source (URL inline), **[D]** = derived here (arithmetic shown),
**[T]** = tuning proposal (a starting value for playtests, not a fact).

---

## 1. Vision: what real eyes give us, and what games keep

### 1.1 Human and prey vision, the parts that matter for detection

- Humans resolve about 1 arcmin at the fovea (20/20 = 30 cycles/degree) and acuity falls steeply with eccentricity
  (to 1/5-1/10 at 10 degrees), but **motion is detected far into the periphery** even where form acuity is poor
  (doc 02, table 1.1; McKee & Nakayama 1984 [R] https://pubmed.ncbi.nlm.nih.gov/6695503/).
- Deer are the opposite trade: behavioural acuity of white-tailed deer is only **4-6 cycles/degree** [R]
  (https://doi.org/10.1674/0003-0031-187.1.90), but their visual system pairs that low spatial resolution with high
  temporal resolution "for efficient detection of movement" (same source). Their M-cones are concentrated in a
  **horizontal visual streak** with a tapetum lucidum over it, and the eye is "specialized for sensitivity in low-light
  conditions and detection of predators" as befits a crepuscular prey species [R] (https://doi.org/10.1139/z08-050).
- Lateral eyes give cervids a wide field and "near panoramic detection of motion", and cervids are dichromats [R]
  (https://pmc.ncbi.nlm.nih.gov/articles/PMC10854973/). Light-adapted deer are more sensitive to short wavelengths
  than long ones and have some UV sensitivity [R] (https://doi.org/10.1002/wsb.438).

### 1.2 A distance-detection curve from first principles

The Johnson criteria give the resolvable line pairs across a target's critical dimension needed for 50 % success:
**detection 1.0 +/- 0.25, orientation 1.4, recognition 4 +/- 0.8, identification 6.4 +/- 1.5** [R]
(https://en.wikipedia.org/wiki/Johnson%27s_criteria). Applying them to an eye with cut-off acuity f (cycles/degree)
and the Sentinel's critical dimension d_c = sqrt(1.857 x 0.6) = 1.06 m [D]:

range(N) = d_c / tan(N / f degrees)

| Observer | f (c/deg) | Detect (N=1) | Recognise (N=4) | Identify (N=6.4) |
|---|---|---|---|---|
| Human, 20/20 | 30 | 1,820 m | 455 m | 285 m |
| Deer | 5 | 304 m | 76 m | 48 m |

[D] (e.g. human detect: 1/30 deg = 2 arcmin = 5.8e-4 rad; 1.06 / 5.8e-4 = 1,820 m).

These are ideal-contrast, foveal, daylight limits. Two field results show how far real detection falls below them:

- At night, drivers' mean **recognition** distance for a pedestrian ranged from **0 m** (older drivers, low beams,
  black clothing) to **220 m** (young drivers, high beams, retroreflective markers on the joints) [R]
  (https://journals.sagepub.com/doi/10.1518/001872005774859980). Markers on wrists and ankles (biological motion) were
  seen at 285 m by young drivers, while a pedestrian with no markings "was usually not seen" [R]
  (https://doi.org/10.1177/154193120805202302).
- Moving limbs attract the eye: with biomotion markers, time to first fixation was 1.1 s vs 3.5 s for a vest alone [R]
  (https://eprints.qut.edu.au/104343/).

Takeaway [D]: contrast, light and limb motion change real detection range by an order of magnitude; distance alone
does not. A perception model needs separate light, contrast and motion terms, not only a cone length.

### 1.3 Flight distances of real animals (ground truth for wildlife tuning)

| Species / condition | Distance | Source |
|---|---|---|
| Roe and fallow deer, observer walking downwind (scent reaches deer) | 64.7 +/- 5.8 m flight distance | [R] https://doi.org/10.2981/wlb.2004.007 |
| Same, upwind / calm | 41.7 / 44.2 m | same |
| Same, dense vegetation | shorter than open field | same |
| Spotted deer / sambar / barking / hog deer, mean FID | 23.7 / 12.1 / 15.4 / 10.4 m | [R] https://doi.org/10.1007/s10344-026-02170-z |
| Same, 95th percentile (wilderness) | 31 / 64 / 23 / 15 m | same |
| Mule deer near a human field station | alert and flight distances shrink close to the station (habituation) | [R] https://doi.org/10.1093/czoolo/60.6.693 |
| Roe deer | alert distance grows with start distance; brighter moonlight **reduces** alert distance | [R] https://hdl.handle.net/11250/3137107 |

Two design-useful observations [D]: (1) the deer "identify" range from 1.2 (48 m) sits inside the measured 42-65 m
flight band, so "flee once the deer can tell what you are" is a plausible rule; (2) wind direction changes flight
distance by ~50 % (64.7 vs 41.7 m), so **smell carried by wind** is a cheap, readable extra sense for animals, and the
game already has a `WindState`.

### 1.4 What shipped stealth games do instead of a physiological model

| Game | Vision model | Awareness model | Source |
|---|---|---|---|
| Thief (1998) | Several ordered 3D view cones per AI (XY angle, Z angle, length, per-stimulus acuity); first cone containing the target wins; a backward, motion-only "false vision" cone gives a sense of being followed. Target visibility = lighting (weighted to the floor under the player) + movement + exposure, 0..1 | Discrete awareness states; rising awareness passes a time filter, falling awareness decays through every intermediate state ("capacitor"); after contact is lost the AI keeps some "free knowledge"; knowledge spreads between AIs by barks, with limits on cascades | [R] https://www.gamedeveloper.com/programming/building-an-ai-sensory-system-examining-the-design-of-i-thief-the-dark-project-i- |
| Thief, feedback | The "light gem" HUD icon was added late because players could not tell how hidden they were | | [R] https://www.gamedeveloper.com/design/building-the-original-i-thief-s-i-revolutionary-stealth-system |
| The Last of Us (2013) | A plain frustum missed players right beside the NPC and saw them too far away; rule adopted: **field of view inversely proportional to distance** (wide near, narrow far). Raycasts to every joint (weighted, 60 % threshold) were unreadable for players; replaced by **one point: chest in stealth, top of head in combat** | A timer rises while seen, falls while unseen; perceived at **~1-2 s** for a typical NPC, lower in combat, higher before first contact. Lost players leave a last-known-position entity; after **10 s or more** unseen, one NPC goes to check | [R] https://www.gameaipro.com/GameAIPro2/GameAIPro2_Chapter34_Human_Enemy_AI_in_The_Last_of_Us.pdf |
| Splinter Cell Blacklist (2013) | Raycasts to **8 bones**; the stance sets how many must be visible to start detection. Cones replaced by boxes (Conviction) then **"coffin" shapes** that widen then narrow with distance, plus a near cone and peripheral shape | One timer whose range is set by the shape the player is in, scaled linearly by distance, shown as a HUD meter; an intermediate "investigate" state. Every sound has a distance and priority; path distance (not straight line) is used; **NPCs off screen hear less** because players cannot see who heard them | [R] http://www.gameaipro.com/GameAIPro2/GameAIPro2_Chapter28_Modeling_Perception_and_Awareness_in_Tom_Clancy%27s_Splinter_Cell_Blacklist.pdf ; [R] https://www.slideshare.net/slideshow/splinter-cell-blacklist-ai/253244376 |
| Hitman: Blood Money (2006) | Disguise quality and behaviour feed suspicion | A green / yellow / red gauge rises (slower with a better outfit) and decays when out of range | [R] https://www.gamesradar.com/hitman-blood-money-interview/ |
| Metal Gear Solid V (2014-15), community measurements | Spotting range by stance and time of day: day ~70 m running, 30 m crouched, 15 m crawling; night ~40 / 25 / 10 m. Camouflage only matters for some stances | Hearing (clear weather): crouch-walk 5 m, walk 10 m, run 15 m; in rain walking drops to 5 m. Reflex mode slows time when spotted | [R, fan-measured, Hard difficulty] https://mgsforums.com/a-complete-guide-to-enemy-hearing-distances-in-met-t51625.html ; [R] https://gamefaqs.gamespot.com/boards/718564-metal-gear-solid-v-the-phantom-pain/72581066 ; [R] https://eu-support.konami.com/hc/en-gb/articles/9667348797975-Metal-Gear-Solid-V-Sneaking |

Two lessons repeat across all of them: **readability beats realism** (Thief's light gem, TLOU's single raycast point,
Blacklist's "off-screen NPCs hear less"), and **detection is a timer, never instant**, with an intermediate
"something is there" state. Walsh also states the core caveat: every shape has an edge where 1 cm outside means
never seen and 1 cm inside means seen within seconds, so feedback must make that edge legible [R, Blacklist chapter].

Games use ranges far below physiology: MGS V's 70 m daylight spot vs the 455 m human "recognise" limit above [D].
The Verdant Valley is 1.5 km across, so physiological ranges would make every creature aware of the player all the
time.

### For this game

1. Build vision from **shape zones + a timer**, not raw cones: a near "personal space" zone (360 degrees, a few
   metres), a primary cone, a wide peripheral zone that reacts only to **motion**, and a far "coffin" whose half-width
   shrinks past a set distance (Blacklist). Field of view per zone, not one angle (TLOU).
2. Score a seen target by multiplying terms (each 0..1): zone base rate x light x contrast x motion x stance/size x
   weather visibility x observer state. Keep the light term separate from the cone so night actually changes play.
3. Use **one line-of-sight ray per observer-target pair per tick** to a single aim point (Sentinel chest while
   unaware, head when alerted; TLOU), plus a second ray to the head only when the first is blocked and the target is in
   the near zone. Never raycast to every bone.
4. Species ranges [T], scaled from 1.3 and the MGS anchor: **deer** alert 90 m day / 50 m night, flee 45 m (65 m if
   downwind scent); **songbirds** flush 15 m; **hawk** notices 150 m; **engineer NPCs** notice 40 m and greet at 8 m.
5. The Sentinel's **visor is a light source**: at night add its emissive contribution to the player's light term
   (a lit visor should be seen from further away than the body). This is a free stealth / wildlife-watching mechanic
   ("dim the visor").
6. Give animals a **scent channel** driven by `WindState`: if the observer is within a downwind sector (e.g. +/-30
   degrees) of the player, multiply its flee distance by 1.5 (from the 64.7 / 41.7 m ratio).

---

## 2. Hearing

### 2.1 Physics and physiology

- Free-field spreading costs **6 dB per doubling of distance**; air absorption is negligible over a few hundred metres
  (4.7-14 dB/km at 1 kHz across the tabulated temperatures and humidities) [R]
  (https://www.fs.usda.gov/t-d/programs/im/sound_measure/helo_appendix5.shtml).
- Dense foliage adds excess attenuation; the Hoover formula is A_f = 0.01 x r x f^(1/3) dB [R]
  (https://strutt.arup.com/help/Environmental_Noise/EnviroFoliageAtten.htm). At 1 kHz (f^(1/3) = 10) that is
  **~0.1 dB per metre of forest**, 10 dB per 100 m [D].
- Footsteps have two bands: a **normal-force band below ~500 Hz** and a **friction band above 1 kHz** up to
  ultrasound; outdoors on soil the high band is much weaker than indoors [R]
  (https://pubs.aip.org/asa/jasa/article/121/3/EL114/952200/Ultrasonic-wave-generation-due-to-human-footsteps).
- Deer hearing (behavioural audiogram): **115 Hz to 54 kHz at 60 dB SPL, best sensitivity -3 dB at 8 kHz**; better
  than humans at high frequencies, worse at low [R]
  (https://pubs.aip.org/asa/jasa/article/127/3/EL111/605917/The-behavioral-audiogram-of-whitetail-deer). (An earlier
  ABR study found 0.25-30 kHz, best at 4-8 kHz [R] https://doi.org/10.2193/2006-326.)
- In a wilderness forest, **over half of the variance of ambient sound level is predicted by wind speed** [R]
  (https://doi.org/10.1121/1.2029139). Ambient level is the masker that decides audibility, so wind and rain must
  feed hearing (MGS V halves walking hearing range in rain, 2.4 above).

### 2.2 A hearing rule that uses the game's data

A noise is heard when its level at the listener exceeds the ambient masker plus a margin [D]:

L_rx = L_src(1 m) - 20 log10(d) - A_foliage(r_forest) - A_occlusion - A_offscreen
heard if L_rx > L_ambient + margin_species

With 6 dB per doubling, a source 10 dB above the masker at 10 m is still audible at 31 m; each extra 6 dB of
loudness doubles the hearing range [D]. A gameplay table follows from that single rule (source levels are [T];
the shape of the table is [D]):

| Sentinel action (L_src at 1 m, [T]) | Calm night, ambient 25 dB, margin 0 | Windy day, ambient 45 dB | Heavy rain, ambient 55 dB |
|---|---|---|---|
| Crouch walk on moss, 50 dB | 18 m | 2 m | <1 m |
| Walk on gravel, 62 dB | 71 m | 7 m | 2 m |
| Sprint on gravel, 70 dB | 178 m | 18 m | 6 m |
| Landing from 2 m on rock, 80 dB | 562 m (cap by design) | 56 m | 18 m |
| Walk on the dam's steel grating, 72 dB | 224 m | 22 m | 7 m |

(Range = 10^((L_src - L_ambient) / 20) m.) The calm-night numbers are too large for play, which is why games clamp
ranges and why species margins matter: use a deer margin of ~6 dB in the wind band where it is sensitive, ~15 dB for
humans not paying attention [T].

Splinter Cell used **path distance** through the level for sound travel and gave each sound a priority [R, 1.4].
In open terrain a straight line plus an occlusion term (2.3) is enough; path distance matters later for the dam
interiors.

### 2.3 Occlusion for perception (not for rendering)

Perception only needs a coarse answer: is the straight path blocked by terrain or a structure? One ray from the
noise to the listener's head: blocked by terrain or a building = -15 dB, blocked only by a tree trunk = -3 dB,
through forest = Hoover term [T]. Rendering-grade occlusion (filters, diffraction) belongs to doc 09.

### For this game

1. Every discrete noise the Sentinel makes (footstep contact, landing, impact, tool use) is a `NoiseEmitted` **fact
   message** with position, source level in dB at 1 m and a kind; footsteps come from the rig's existing footstep
   event clips, so one source drives both audio (doc 09) and perception.
2. Source levels live per surface and per gait in `perception.ron` (section 5), multiplied by a mass factor so the
   120 kg Sentinel is louder than a human on the same surface.
3. `L_ambient` is computed once per tick from the weather (`WindState`, `WeatherBlend` rain amount) plus local
   sources (river, waterfall within N metres); creatures near the waterfall should be nearly deaf to the player.
4. Off-screen listeners take an extra -6 dB (Blacklist's fairness rule) [T].
5. Clamp every hearing range to a designer maximum (e.g. 120 m) so calm nights do not alert half the valley.

---

## 3. Awareness meters: turning stimuli into states

### 3.1 Model

One scalar per observer-target pair, a in [0, 1] [D, synthesised from 1.4]:

- rise: da/dt = S / t_full, where S is the summed stimulus (vision score + hearing score + scent) and t_full is the
  time to full awareness at S = 1;
- hold: after the last stimulus, a stays put for t_hold;
- fall: then da/dt = -r_decay, passing through every intermediate state (Thief's capacitor);
- thresholds with hysteresis: **Unaware < 0.25 <= Curious < 0.6 <= Alarmed < 1.0 <= Reacting** (flee, approach,
  engage); dropping a state needs a ~0.1 lower value.

TLOU's 1-2 s and Blacklist's distance-scaled timer map onto t_full = lerp(t_near, t_far, d / zone_range) [D].
With the reaction floor of doc 05 (0.2 s + 0.15 s for a choice), no state change may happen within 0.2 s of the
first stimulus [R, doc 05 section 3.3].

### 3.2 Starting numbers [T]

| Observer | t_near | t_far | t_hold | r_decay | Notes |
|---|---|---|---|---|---|
| Deer | 0.6 s | 3.0 s | 4 s | 0.08/s | Curious = head up, ears turned (classic vigilance pose); Alarmed = tail flag, stamp; Reacting = flee |
| Songbird | 0.3 s | 1.0 s | 2 s | 0.2/s | Flush straight to Reacting above 0.6 |
| Hawk | 1.0 s | 4.0 s | 6 s | 0.05/s | Circles over a Curious target |
| Engineer NPC | 1.0 s | 2.5 s | 10 s | 0.05/s | Curious = turn head; Reacting = greet or flinch from a hard landing |
| Hostile machine (future) | 1.5 s | 5.0 s | 10 s | 0.03/s | Halve t_* once in combat (TLOU); keep last-known position |

### 3.3 Knowledge, not omniscience

When contact is lost, store a **last-known position + time** and act on that (TLOU) [R, 1.4]. Alarm spreads by
"barks": deer snort / tail flag and bird alarm calls raise nearby animals' awareness (mule deer do respond to marmot
alarm calls, listed in [R] https://doi.org/10.1093/czoolo/60.6.693), with a cascade limit (Thief) so one deer does not
empty the valley.

### 3.4 Feedback

Players must read the meter. Thief needed a light gem, Blacklist a HUD arc, Hitman a coloured gauge [R, 1.4].
For wildlife the readable channel is the animal's body: the head-up pose, ears, tail flag, a snort sound; for NPCs a
head turn and a short bark. A small directional indicator near the crosshair can be an accessibility option.

### For this game

1. Implement 3.1 as a pure function in `sdk/ai` (`awareness_step(a, stimulus, dt, params) -> (a, state)`) and
   proptest it: monotone rise, hold time respected, never skips a state on the way down, 0.2 s floor.
2. Each state change sends an `AwarenessChanged { observer, target, from, to }` fact; animation and audio react to
   it in `scene`, never in `logic`.
3. Every animal species needs a readable Curious pose and Alarmed sound before it may flee (no flee without a tell).
4. Add an accessibility option "show awareness indicators" (off by default for wildlife, on for future enemies).
5. Store last-known positions on the observer; forbid reading the true player transform in decision code except
   through perception (a test can assert decisions only query the `Awareness` component).

---

## 4. Decision making: FSM, behaviour trees, utility, GOAP

### 4.1 The options

- **FSM**: right when behaviour is "doing X until event Y". F.E.A.R. kept an FSM of only three states (Goto, Animate,
  UseSmartObject) and moved all transition logic into a **STRIPS-style planner using A\***, because "the complexity of
  the combination and interaction of all of the behaviors" became unmanageable with one AI programmer [R]
  (https://www.gamedevs.org/uploads/three-states-plan-ai-of-fear.pdf).
- **Behaviour trees**: ordered priorities and sequences, easy to debug, but multivariate trade-offs ("hungry but
  scared") become deep nested conditions.
- **Utility AI**: score each option on a common 0..1 scale through **considerations** (input -> response curve) and
  pick the best or a weighted random of the best. Popularised by Dave Mark and Kevin Dill (GDC AI Summit 2010) [R]
  (https://gdcvault.com/play/1012841/Improving-AI-Decision-Modeling-Through), and scaled to "hundreds of types of
  agents" in Guild Wars 2 as the Infinite Axis Utility System with an influence-map engine, using "significantly less
  processing time" [R] (https://gdcvault.com/play/1021848/Building-a-Better-Centaur-AI). In Heart of Thorns most
  response curves came "from a small palette of preset curves", and "mandatory considerations" (don't interrupt a
  running action, don't move when immobilised) act as switches [R] (https://doi.org/10.1201/9780429055058-26).
- **GOAP / HTN**: plans multi-step sequences toward goals; expensive and over-powered for ambient wildlife, useful
  later for engineers doing repair jobs or for squad enemies.

### 4.2 Bevy crates, checked for Bevy 0.20 (2026-12-09)

| Crate | Model | Latest Bevy support found | Source |
|---|---|---|---|
| `big-brain` | Utility AI (Scorers, Actions, Thinkers; composite scorers Product, Sum, Winning, Measured, AllOrNothing) | crates.io 0.22 on Bevy 0.15; development moved to Codeberg, last update "Updated to Bevy 0.17" (2025-10-07); GitHub repo archived | [R] https://crates.io/crates/big-brain ; [R] https://codeberg.org/zkat/big-brain ; [R] https://docs.rs/big-brain/latest/big_brain/scorers/index.html |
| `bevy_behave` | Behaviour trees; leaf tasks are spawned entities reporting status by triggers | 0.5.0 on Bevy 0.18 (2026-02-06) | [R] https://crates.io/crates/bevy_behave |

Neither targets Bevy 0.20, which this project pins. The project rule is "prefer proven crates ... check crates.io for
Bevy 0.20 support before adding one" (`CLAUDE.md`). A utility selector is ~200 lines of pure Rust (score =
product of considerations, with the IAUS compensation factor), so the recommendation is a small in-house module now,
with the option of adopting big-brain if it reaches Bevy 0.20.

### 4.3 Recommended split

- **Utility** for choosing what an animal or NPC wants (graze, drink, rest, watch, flee, follow path, greet).
- **Small FSMs** inside each chosen action for its own steps (flee: pick escape vector -> run -> stop and look back).
- **GOAP later** only for engineers' multi-step jobs (fetch part -> walk to site -> repair animation) if utility +
  hand-made sequences prove insufficient.

### For this game

1. `sdk/ai/utility.rs` (pure): `Consideration { input, curve, weight }`, curves from a preset palette (linear,
   quadratic, logistic, inverse, step) with RON names; `score_option(&[f32]) -> f32` as a product with a
   compensation term `s' = s + (1 - s) x (1 - 1/n) x s` per factor so options with many considerations are not
   punished for their count [T]; proptest monotonicity and range.
2. Options carry **mandatory considerations** (cooldown, "already committed", "needs path") that zero the score.
3. Add **inertia**: the current option gets +10 % score and a minimum commit time (e.g. 2 s) to stop flip-flopping
   [T].
4. Pick with weighted random among options within 10 % of the best (stops identical herds) using the existing
   counter-based RNG in `sdk/world/random.rs` so runs stay deterministic per seed.
5. Re-evaluate the decision at the perception tick rate (section 5.2), not every frame.

---

## 5. ECS-friendly architecture and data

### 5.1 Layers and data flow (follows `CLAUDE.md`)

```
sdk/ai           pure maths + data: zones, light curve, hearing rule, awareness_step, utility scoring,
                 PerceptionTuning (serde, validated, embedded perception.ron)
sdk/physics      + line_of_sight(from, to, groups) -> bool, wraps Rapier (only sdk names Rapier)
events/messages/ai.rs   facts: NoiseEmitted, AwarenessChanged, CreatureFled; order: (none yet)
logic/ai         Senses / Awareness / Brain components; perception + decision systems (AiSet::Sense,
                 Think, Act inside GameSet::Logic, run_if Playing); writes intents for creatures
scene/wildlife   spawns animals (RegionScoped), animation from AwarenessChanged / intents, dev gizmos
```

Components (per observer): `Senses { species: SpeciesId }` (static), `Awareness { per_target: SmallVec<...> }`,
`Brain { current_option, since, scores }`, `PerceptionBucket(u8)`. Per emitter: `VisibleTarget { aim_offsets,
size }`, `LightExposure(f32)` (computed from `SunState` illuminance, moon, local lights and the visor). Per-frame
values stay components (project rule); discrete noises are messages.

### 5.2 Staggered updates and budgets

- **Timeslicing**: spread decisions over frames; e.g. 20 % of NPCs per frame cuts decision cost by 80 %, and the
  animation layer hides the latency [R] (https://allenchou.net/2017/03/timeslicing-batched-algorithms-across-multiple-frames/).
- **Event-driven** sensing (only re-evaluate when something changes) as the alternative to a time-sliced loop [R]
  (https://www.gameaipro.com/GameAIProOnlineEdition2021/GameAIProOnlineEdition2021_Chapter02_Efficient_Event_Based_Simulations.pdf).
- AI LOD by "criticality" rather than raw distance (LOD Trader) [R]
  (http://www.gameaipro.com/GameAIPro/GameAIPro_Chapter14_Phenomenal_AI_Level-of-Detail_Control_with_the_LOD_Trader.pdf).
- TLOU ran 20-40 navmesh pathfinds per frame in ~4 ms of SPU time but only **one** fine grid path per frame, NPCs
  waiting their turn [R, TLOU chapter]; Thief ordered checks cheapest to most expensive [R, Thief article].

Proposal [T]: perception ticks at 10 Hz within 60 m of the player, 4 Hz to 200 m, 1 Hz to 500 m, off beyond (animals
there run a cheap ambient wander). Buckets: `bucket = entity.index() % 10`, each frame processes the buckets due.
Cheap-to-expensive order: distance cull -> zone test (dot products) -> light/motion score -> **raycast only if the
score could change state**. Hard budget: 48 line-of-sight rays per frame; excess pairs keep last frame's visibility.

### 5.3 Proposed `assets/config/perception.ron` schema

```ron
// PerceptionTuning: embedded, validated (sdk/assets/embedded), DataError<PerceptionTuning> + fallback.
(
    version: 1,
    update: (
        bands: [ (max_m: 60.0, hz: 10.0), (max_m: 200.0, hz: 4.0), (max_m: 500.0, hz: 1.0) ],
        rays_per_frame: 48,
        buckets: 10,
    ),
    // Illuminance at the target (lux) -> light factor, interpolated in log10(lux).
    light_curve: [ (lux: 0.0001, f: 0.03), (lux: 0.1, f: 0.2), (lux: 10.0, f: 0.6), (lux: 1000.0, f: 1.0) ],
    visor_night_bonus: 0.25,            // added to the light factor when the visor is lit and lux < 10
    stance: { "stand": 1.0, "crouch": 0.6, "prone": 0.35 },
    motion: (still: 0.3, walk: 0.7, sprint: 1.0, ref_speed_mps: 4.0),
    noise_sources_db: {                // dB at 1 m, before mass factor
        "footstep": { "grass": 54.0, "gravel": 62.0, "rock": 60.0, "moss": 48.0, "mud": 56.0,
                      "metal": 70.0, "wood": 64.0, "water_shallow": 66.0 },
        "landing_per_mps": 4.0,        // + dB per m/s of impact speed
    },
    mass_factor_db: 4.0,                // Sentinel vs human on the same surface
    offscreen_hearing_db: -6.0,
    hearing_cap_m: 120.0,
    species: {
        "deer": (
            zones: [
                (kind: Near,       half_angle_deg: 180.0, range_m: 6.0,   base: 1.0, motion_only: false),
                (kind: Primary,    half_angle_deg: 60.0,  range_m: 90.0,  base: 0.8, motion_only: false),
                (kind: Peripheral, half_angle_deg: 150.0, range_m: 60.0,  base: 0.5, motion_only: true),
                (kind: Coffin,     half_width_m: 20.0,    range_m: 140.0, base: 0.3, narrow_from_m: 90.0),
            ],
            low_light_shift_decades: 1.5,  // crepuscular eyes: light curve shifted toward darker
            hearing_margin_db: 6.0,
            scent: (sector_deg: 30.0, flee_mult: 1.5),
            awareness: (t_near: 0.6, t_far: 3.0, t_hold: 4.0, decay: 0.08,
                        thresholds: (curious: 0.25, alarmed: 0.6, react: 1.0), hysteresis: 0.1),
            flee_distance_m: 45.0,
            alarm_radius_m: 60.0,          // bark spreads to same species within this radius
        ),
        // "songbird", "hawk", "fish", "engineer", ... same shape
    },
)
```

Validation rules: ranges > 0, angles 0-180, curves sorted by lux, thresholds strictly increasing, hz > 0, every
surface name known to the terrain splat layers.

### 5.4 Debugging

Dev-only gizmos (behind `--features dev`, like `SENTINEL_CAMERA_GIZMOS`): zones per observer coloured by state,
rays (green clear, red blocked), heard noises as expanding rings, and an egui table of the top observers' awareness
and utility scores. A `SENTINEL_AI_DEBUG=1` env var fits the existing dev-variable pattern.

### For this game

1. Create `sdk/ai` (pure) + `perception.ron` (embedded, validated, fallback) + `logic/ai` + `scene/wildlife`
   following the five-layer rule; `events/messages/ai.rs` holds `NoiseEmitted`, `AwarenessChanged`, `CreatureFled`,
   registered with `register_messages!`.
2. Add `sdk::physics::line_of_sight` with a new collision group `SIGHT_BLOCKER` (terrain, structures, large rocks,
   trunk colliders), so the player capsule and foliage cards never block sight by accident.
3. Ship the staggered scheduler (buckets + bands + ray budget) from day one; add a perf-harness counter for rays per
   frame and perception ms (the project already writes `perf.csv`).
4. Headless tests in the style of `logic/world/test_support.rs`: a deer at 40 m detects a sprinting Sentinel in day
   within 1 s and not a still crouched one at night within 10 s; a deer downwind flees at 1.5x distance; rain halves
   the hearing range of a walk.
5. First playable target: 6-10 deer, a flock of birds and 3 engineers in Verdant Valley, all on this one perception
   path; enemies later reuse it with different species entries.

---

## References (inline above; main ones listed)

- Thief sensory system (Leonard 2003): https://www.gamedeveloper.com/programming/building-an-ai-sensory-system-examining-the-design-of-i-thief-the-dark-project-i-
- TLOU human enemy AI (McIntosh, Game AI Pro 2 ch. 34): https://www.gameaipro.com/GameAIPro2/GameAIPro2_Chapter34_Human_Enemy_AI_in_The_Last_of_Us.pdf
- Splinter Cell Blacklist perception (Walsh, Game AI Pro 2 ch. 28): http://www.gameaipro.com/GameAIPro2/GameAIPro2_Chapter28_Modeling_Perception_and_Awareness_in_Tom_Clancy%27s_Splinter_Cell_Blacklist.pdf
- F.E.A.R. planning (Orkin 2006): https://www.gamedevs.org/uploads/three-states-plan-ai-of-fear.pdf
- Utility theory (Dill & Mark, GDC 2010): https://gdcvault.com/play/1012841/Improving-AI-Decision-Modeling-Through
- Deer acuity: https://doi.org/10.1674/0003-0031-187.1.90 ; deer eye: https://doi.org/10.1139/z08-050 ; cervid review: https://pmc.ncbi.nlm.nih.gov/articles/PMC10854973/
- Deer hearing: https://pubs.aip.org/asa/jasa/article/127/3/EL111/605917/The-behavioral-audiogram-of-whitetail-deer
- Deer flight distances: https://doi.org/10.2981/wlb.2004.007
- Night pedestrian recognition: https://journals.sagepub.com/doi/10.1518/001872005774859980
- Johnson criteria: https://en.wikipedia.org/wiki/Johnson%27s_criteria
