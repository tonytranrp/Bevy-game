# 05 - Balance, reaction time and hit response for the Sentinel

Research input for a balance / stumble / hit-reaction layer on top of the existing locomotion (`logic/character`,
`sdk/animation/locomotion.rs`, `scene/characters/player/sentinel.rs`) and the Tnua capsule (`sdk/physics/controller`).
It does not repeat gait, landing or traversal numbers: those are in `01_human_locomotion.md` (gait, starts/stops,
landing tiers), `02_human_vision_and_camera.md` (saccade / pursuit latencies, camera shake) and
`04_traversal_and_climbing.md` (falls, ledges). Input buffering and hit-stop as *game feel* are in
`06_game_feel_and_input_response.md`; this file covers the body.

Subject: the Sentinel, 1.857 m, controller mass 120 kg (`controller.ron`), hip height ~0.98 m (doc 04, 3.1).

Tags: **[R]** = from a cited source, **[D]** = derived here (arithmetic shown), **[T]** = tuning proposal (a starting
value for playtests, not a fact). Every [R] carries its source URL inline.

---

## 1. Centre of mass, base of support and the capture point

### 1.1 The static rule and its dynamic extension

The classic standing rule is that the vertical projection of the centre of mass (CoM) must lie inside the base of
support (BoS, the polygon spanned by the feet). Hof, Gazendam and Sinke extended it to moving bodies with an inverted
pendulum: the CoM position **plus its velocity times sqrt(l/g)** must lie inside the BoS, where l is leg length. They
named this point the **extrapolated centre of mass (XcoM)**, defined the **margin of stability** b as the minimum
distance from XcoM to the BoS edge, and the **temporal margin** tau as the time until the BoS edge is reached without
intervention [R] (https://pubmed.ncbi.nlm.nih.gov/15519333/).

In formula form (Hof 2008): xi = x + v / omega0, with omega0 = sqrt(g / l) the pendulum eigenfrequency. If |xi| is
inside the centre of pressure (CoP) limit, the CoM slows, stops and returns; if xi is beyond it, the CoM keeps going
and a new support (a step) is needed [R] (https://www.sciencedirect.com/science/article/abs/pii/S0167945707000747).

Pratt et al. reached the same point from robotics and called it the **capture point**: the place on the ground where
a biped must step to come to a complete stop. The **capture region** is the set of such points; where it intersects
the current BoS, no step is needed, otherwise the robot must step. Adding a flywheel (upper-body rotational inertia)
enlarges the capture region, which is the robotics view of the human "hip strategy" [R]
(https://www.cs.cmu.edu/~cga/legs/Pratt_Goswami_Humanoids2006.pdf).

### 1.2 During walking and running the rule is different

While walking, the CoM is outside the BoS most of the time; stability comes from **placing the next foot** relative to
the CoM state of the previous step, mostly by modulating hip abductors in swing, with ankle moments in stance as a
secondary strategy [R] (https://pmc.ncbi.nlm.nih.gov/articles/PMC6030625/). Hof proposed that lateral foot placement
follows the XcoM with a near-constant offset, which makes balance in gait a simple control law [R]
(https://www.sciencedirect.com/science/article/abs/pii/S0167945707000747). Physics-based controllers use the same idea:
SIMBICON sets the swing-hip target as a base angle plus gains on the CoM-to-stance-ankle distance d and the CoM
velocity v (theta_d = theta_d0 + c_d d + c_v v), and survives pushes, slopes and unexpected steps with that alone [R]
(https://www.cs.ubc.ca/~van/papers/2007-siggraph-simbicon.pdf).

### 1.3 Numbers for the Sentinel

With l ~ 1.0 m (hip height 0.98 m, CoM about 0.55 x stature = 1.02 m) [D]:

- omega0 = sqrt(9.81 / 1.0) = 3.13 rad/s; 1 / omega0 = **0.32 s** [D].
- Capture-point offset from the CoM = v x 0.32 s [D].
- A push of impulse J on the 120 kg body gives Delta v = J / 120 [D].

| Impulse J (N s) | Delta v (m/s) | Capture-point offset (m) | Likely response (section 2.3) |
|---|---|---|---|
| 30 | 0.25 | 0.08 | absorbed in place (ankle) |
| 60 | 0.50 | 0.16 | at the BoS edge (hip) |
| 120 | 1.0 | 0.32 | one step |
| 240 | 2.0 | 0.64 | one long step or two steps |
| 480 | 4.0 | 1.28 | beyond reach: knockdown |

The standing BoS needs measuring on the rig. Placeholder [T]: foot length ~0.28 m (0.15 x stature), CoM ~0.05 m in
front of the ankle, so ~0.15 m forward margin, ~0.10 m backward, ~0.17 m lateral at a 0.25 m stance width.

### For this game

1. Add a pure function `capture_point(com_xz, vel_xz, com_height) -> Vec2` in `sdk/animation` (or `utils/math`) with
   omega0 = sqrt(g / com_height); unit-test it against the table above.
2. Derive the BoS polygon each frame from the two foot contact positions the locomotion layer already knows
   (contact curves in `tests/rig_golden`), not from the capsule: the capsule has no feet.
3. When standing, judge balance by the margin b = signed distance from capture point to the BoS edge. When moving,
   judge it by the distance between the capture point and the *next planned* footfall (section 1.2), never by "CoM
   inside BoS" (it is outside most of the time in gait).
4. Express every hit, explosion and collision as an impulse in N s on the body, so the table above is the single
   bridge between gameplay damage and the body's response.

---

## 2. Ankle, hip and stepping strategies

### 2.1 What humans do

Horak and Nashner perturbed standing subjects on platforms. On a normal surface, small brief translations produced
stereotyped muscle activity at **73-110 ms**, starting at the ankle and radiating to thigh and trunk: the **ankle
strategy**, which moves the body as an inverted pendulum about the ankles. On a support shorter than the foot, the
same perturbation produced the opposite proximal-to-distal pattern with little ankle torque and a horizontal shear
force: the **hip strategy**. Intermediate surfaces gave mixtures [R]
(https://doi.org/10.1152/jn.1986.55.6.1369). Diener, Horak and Nashner found absolute latencies of **94-145 ms** and
burst durations of **75-100 ms**, independent of perturbation velocity and amplitude; the *size* of the response scaled
with the stimulus, not its timing [R] (https://journals.physiology.org/doi/abs/10.1152/jn.1988.59.6.1888).

Strategy choice is not a hard switch. Park, Horak and Kuo applied 3-15 cm backward translations and found joint
torques scaled with magnitude; **hip gains increased and ankle gains decreased nearly linearly** with perturbation
size, a gradual blend rather than an abrupt change at a biomechanical limit [R]
(https://doi.org/10.1007/s00221-003-1674-3). Runge et al. defined the two strategies by joint torques [R]
(https://doi.org/10.1016/s0966-6362(99)00032-6).

When the push is large, people step. In unpredictable 600 ms platform translations, subjects stepped in **98 %** of
trials; young adults usually needed one step, older adults took extra steps in 63 % of trials [R]
(https://doi.org/10.1093/gerona/51a.6.m289). The onset of a recovery step after a forward fall is remarkably constant:
**~280-293 ms**, earlier (250 ms) only for short steps or larger initial lean; swing lasted **140-185 ms** in the fast
conditions [R] (http://www.cs.cmu.edu/~cga/falling/do.pdf). Perturbation-evoked steps run about **twice as fast** as
visually cued voluntary steps, with both preparation and swing shortened, and still keep an anticipatory postural
adjustment [R] (https://doi.org/10.1080/00222895.1996.9941730). Maki and McIlroy report reactions as early as ~80 ms and
show they still draw on attention and cortex [R] (https://doi.org/10.1007/s00702-007-0764-y).

### 2.2 Timeline of a human push response [R, summarised above]

| Time after push | What happens |
|---|---|
| 0-70 ms | Passive: the body moves only by inertia and joint stiffness |
| 73-145 ms | Automatic postural response begins (ankle, then thigh, then trunk; or reversed for hip) |
| ~150-250 ms | Anticipatory weight shift off the stepping leg (if a step is coming) |
| ~250-290 ms | Step foot lifts off |
| +140-185 ms | Step swing; foot lands ~0.4-0.5 s after the push |
| later | Extra steps if the first was too short |

### 2.3 Mapping to game tiers

A game cannot wait 0.4-0.5 s for the foot to land: the player would read it as lag (doc 06, section 1). The rule is to
keep the *order* of human events and compress the *timing* [T].

| Tier | Trigger (standing; margin b in metres) | Body response | Timing [T] |
|---|---|---|---|
| 0 Absorb | b > 0.05 (capture point well inside BoS) | Ankle sway: whole body pitches as one segment, pelvis offset <= 3 cm | onset next frame, settle 0.3-0.4 s |
| 1 Hip | 0 < b <= 0.05 | Hip strategy: torso counter-pitch 8-15 deg, arms abduct 10-20 deg, knees soften | onset 0.08-0.12 s, settle 0.5 s |
| 2 Step | capture point outside BoS, within single-step reach | One step toward the capture point (+0.05 m overshoot) | lift-off 0.12-0.18 s, swing 0.15-0.2 s |
| 3 Stumble | beyond one step, within ~2.5 x reach | 2-3 shortening steps, torso lean toward the push | 0.6-1.2 s total |
| 4 Fall / knockdown | beyond stumble reach, or airborne at impact | Knockdown (authored or physics), then get-up | see section 4 |

Single-step reach for the Sentinel: **0.7 m** from the stance foot [T] (about 0.7 x hip height; human compensatory step
lengths vary with direction, so tune it in play).

### For this game

1. Implement the five tiers as a pure classifier `balance_tier(margin_m, capture_dist_m, airborne) -> BalanceTier` in
   `sdk/animation` with thresholds in a new tuning file (e.g. `assets/config/balance.ron`, type in `sdk`), as the
   architecture requires for tuning numbers.
2. Blend ankle -> hip continuously with the margin (Park et al.: gains change linearly), e.g.
   hip_weight = clamp((0.05 - b) / 0.05, 0, 1); do not pop between "ankle" and "hip" clips.
3. Start the visible counter-response 0.08-0.12 s after the hit (human 73-145 ms) but show the passive displacement on
   the very next frame, so cause and effect stay readable.
4. Compress stepping to lift-off 0.12-0.18 s and swing 0.15-0.2 s (humans 0.28 s and 0.14-0.19 s): fast enough to
   read as a reaction, slow enough for the heavy robot (doc 01 section 10).
5. Place the recovery foot at the capture point plus 0.05 m in the push direction (a slight overshoot stops the CoM
   instead of leaving it on the edge), clamped to the 0.7 m reach; if the clamp bites, escalate to tier 3.
6. While walking or running, apply tiers 0-2 by shifting the *next* footfall (SIMBICON-style d and v feedback) plus a
   lean; only enter the stumble state when the needed shift exceeds ~0.35 m [T] (half the single-step reach).

---

## 3. Reaction times: what the player and the AI can do

### 3.1 Human numbers

| Measure | Value | Source |
|---|---|---|
| Simple RT, light | ~190 ms (college age, classic figure) | [R] https://facultypsy.hope.edu/psychlabs/exp/reactiontime/docs/RT_Literature_Review.pdf |
| Simple RT, sound | ~160 ms | same |
| Simple RT, calibrated visual test, 1469 adults | 231 ms mean, 213 ms after hardware-delay correction; +0.55 ms per year of age | [R] https://doi.org/10.3389/fnhum.2015.00131 |
| Simple vs recognition RT | ~220 vs ~384 ms (Laming 1968, as reviewed) | [R] Kosinski review, above |
| Choice RT | grows with log of the number of alternatives (Hick's law) | [R] https://doi.org/10.1080/17470218.2017.1322622 |
| Computer-measured simple RT in a lab course | ~268 ms (includes device delay) | [R] Kosinski review |
| Automatic postural response | 73-145 ms | section 2.1 |
| Stumble reflex peaks (obstacle in swing) | ~40, 75, 110, 160 ms | [R] https://doi.org/10.1152/jn.2000.83.4.2093 |

Two practical consequences:

- **Sound is ~30 ms faster than sight** for a simple reaction (160 vs 190 ms) [R, Kosinski]. A hit's audio cue should
  never lag its visual cue.
- A player who must *choose* (block left vs dodge right) needs a recognition/choice time well above 300 ms [R, Laming via
  Kosinski], plus the system latency of the game (60-100 ms, doc 06) and the action's own startup.

### 3.2 Telegraph windows [D]

Earliest useful defensive input after an enemy cue = choice RT (~0.35 s) + system latency (~0.08 s) = ~0.43 s, before
the defensive action's own startup. So:

- Attacks meant to be **reactable** need a telegraph >= **0.5 s** before the hit frame, plus the startup of the
  intended answer (e.g. a 0.1 s dodge startup -> 0.6 s) [D].
- Attacks meant to be **readable but hard** can go to 0.35-0.45 s (simple-RT territory, only when the player already
  knows which answer to give) [D].
- Below ~0.25 s an attack is effectively unreactable and must be avoided by positioning, not reflex [D].

### 3.3 AI reaction to the player

To feel fair, enemies should react to the player no faster than humans react to them. Simple-RT 190-230 ms is a good
floor for "alert" AI; add 100-200 ms for choices (Hick) [D].

### For this game

1. Add `reaction_floor_s: 0.2` and `choice_extra_s: 0.15` to AI tuning when enemies arrive; jitter each by +/-0.05 s so
   reactions do not look robotic (ironic for a robot, but it reads as cheating otherwise) [T].
2. Rule for every enemy attack: telegraph >= 0.5 s + the startup of the intended counter. Store the telegraph time on the
   attack data and assert it in a test.
3. Play the hit sound on the same frame as the hit flash/reaction start; never schedule impact audio later than the
   visuals (sound is the faster channel).
4. For the player's own hit reactions, no input is required in the first 0.2 s (nobody can react sooner); design any
   "recovery input" (tech roll, brace) to be accepted from 0.2 s onward, with a buffer (doc 06 section 2).

---

## 4. Perturbation recovery and stumbles while moving

### 4.1 Trips

When the swing foot is blocked, humans use two main strategies chosen by the phase of swing. Early in swing: the
**elevating strategy** (flex the swing limb over the obstacle while the stance leg extends and rises onto the toes,
raising the CoM to buy time). Late in swing: the **lowering strategy** (put the foot down at once, flat or on the
forefoot, with a shortened step, then lift it over the obstacle on the next step). Reflex latencies were 60-140 ms [R]
(https://pubmed.ncbi.nlm.nih.gov/7705511/). Treadmill studies found all subjects used elevating after early-swing and
lowering after late-swing perturbations [R] (https://doi.org/10.1152/jn.2000.83.4.2093). A third "delayed lowering"
strategy exists, and swing percentage alone does not fully predict the choice [R]
(https://pmc.ncbi.nlm.nih.gov/articles/PMC8086400/).

### 4.2 Multi-step recovery

Elderly subjects in McIlroy and Maki took additional steps twice as often as the young and directed them to protect
lateral stability [R] (https://doi.org/10.1093/gerona/51a.6.m289). For a game, the important point is that a large push
is recovered by **a sequence of shortening steps**, each placed nearer to the (moving) capture point, not by one giant
step.

### 4.3 What triggers a stumble in this game

The Sentinel has no tripping obstacles yet, but these will appear: running into a waist-high rock at 6.5 m/s, a foot
landing on a ledge edge, being hit mid-stride, landing on a slope beyond `max_slope_deg`.

| Event | Detection | Response [T] |
|---|---|---|
| Foot blocked in early swing (< 50 % swing) | foot IK target ray hits geometry above step height | elevating: raise swing foot +0.15-0.25 m, stance heel-off, keep speed -20 % for 1 step |
| Foot blocked in late swing (>= 50 %) | same | lowering: plant now, shorten step 40-60 %, next swing lifts over |
| Body hit while moving | impulse message | shift next footfall (1.6), lean, tier 2-3 if needed |
| Running into a wall / large rock above step height | capsule contact with horizontal speed > 2 m/s | stop with a 1-2 step stumble back, camera impulse |
| Landing near an edge | capture point outside new BoS at touchdown | tier 1-2 using the landing as the new stance |

### For this game

1. Use the existing foot contact phase (0..1 of swing) to choose elevating (< 0.5) vs lowering (>= 0.5); do not
   randomise, so players learn it.
2. Stumble = 2-3 steps, each 60-75 % the length of the previous, ending in a 0.2-0.3 s settle [T]. Speed during a
   stumble is limited to the stumble's own step velocity; player input steers only the direction (+/-30 deg) [T].
3. Running into geometry above step height at > 4 m/s (run speed) should not be a dead stop: convert the blocked
   velocity into a short stumble back and a camera impulse, so collisions read as a heavy body hitting something.
4. Never stumble on the player's own jump landing below the "hard" landing tier of doc 01 (7.2); stumbles are for
   external causes and for misjudged edges.

---

## 5. Hit reactions and flinches

### 5.1 What a hit reaction must communicate

Hit reactions are gameplay information, not decoration: they show that damage happened, its direction and its
intensity, and whether an action was interrupted, staggered or knocked down; damage code should decide the reaction
class and animation should only provide variety inside it [R]
(https://nikoff.cc/resources/hit-reaction-animation-guide). Mike Jungbluth's breakdown puts the minimum animation set at
four directions x light/heavy (8 clips), ~16 for shooters (~24 with head hits), and argues procedural impacts beat
additive blends when asset cost is high; impact also needs VFX, UI, audio, camera shake, hit-stop and rumble together
[R] (https://confpad.io/conferences/konsoll-2016/anatomy-of-a-hit-reaction).

### 5.2 Durations

A practitioner reference table gives starting lengths [R]
(https://playermotion.games/playbook/hit-reaction-animations):

| Reaction | Directions | Typical length |
|---|---|---|
| Light flinch | front/back/left/right | 0.3-0.5 s |
| Heavy stagger | front/back/left/right | 0.6-1.0 s |
| Knockback | front/back | 0.8-1.2 s |
| Knockdown | front/back | 1.5-2.5 s |
| Get-up | front/back | 1.5-2.0 s |

Faster games want shorter reactions, because a long stagger takes control from the player [R, same]. One engine
default for reaction blend in/out is 0.1 s / 0.25 s, with 0.1-0.5 s recommended [R]
(https://docs.gamecreator.io/melee/reactions/).

### 5.3 Heavy robot vs human

The Sentinel is a 120 kg armoured body. Small hits should move it *less* than a human (more mass, Delta v = J/m), but
heavy hits should show mass through *delayed, larger* settling (more inertia), not through a bigger snap. This matches
doc 01's weight cues: slower settling, lower peak accelerations, longer follow-through.

### 5.4 Player vs enemy

For the player character the reaction must protect control: a full-body interrupt on every light hit causes
"stunlock" frustration. For enemies, reactions are the player's reward and can be bigger. Elder Scrolls Online's
animation style did not allow full-body interrupts, so the team added health bars and damage numbers to communicate hits
[R, Jungbluth talk summary above].

### For this game

1. Reaction classes for the player (owned by `logic`, driven by impulse J and a poise value) [T]:
   - **Tick** (J < 30 N s): additive only, spine/head/arms, 0.2-0.3 s, no control loss.
   - **Flinch** (30-90 N s): additive upper-body flinch masked off the legs, 0.3-0.45 s, movement kept with a 20-30 %
     speed dip for 0.2 s.
   - **Stagger** (90-200 N s or poise broken): tier 2-3 balance response; control lost for 0.3-0.45 s, then movement and
     dodge cancel the rest (total 0.6-0.9 s).
   - **Knockback / knockdown** (> 200 N s or airborne): 0.8-1.2 s knockback or 1.5-2.0 s knockdown; get-up 1.0-1.5 s,
     cancellable into a roll after 0.6 s.
2. Poise: each hit adds J to a poise meter that decays at ~100 N s per second [T]; crossing a threshold (e.g. 250 N s)
   forces a stagger. After any stagger or knockdown, grant 0.6-1.0 s of "no new stagger" (flinches still play) to
   prevent stunlock [T].
3. Direction: compute the hit direction in the player's local frame and pick among front/back/left/right (4 for light,
   4 for heavy = 8 clips, Jungbluth's minimum). Write the naming rule ("hit_from_left" = attacker on the left) in the
   clip README before authoring, since teams often invert it (nikoff guide).
4. Every reaction class sends a fact message (`PlayerFlinched`, `PlayerStaggered`, `PlayerKnockedDown`, past tense per
   `events/` naming) so camera, audio, rumble and UI react from one source.

---

## 6. How games implement it

### 6.1 Techniques, cheapest first

| Technique | What it is | Cost / risk | Source |
|---|---|---|---|
| Additive directional clips | Short additive poses/clips layered on locomotion, often masked to the upper body | Cheap; can look canned; full-body masks make the root "spaz" | [R] https://forums.unrealengine.com/t/how-to-do-directional-additive-hit-animations/2063951 |
| Procedural spring offsets | Impulse drives a critically damped spring on spine/neck/shoulder rotations; responsive movement stays separate from detailed motion | Cheap, infinite variety, needs tuning | [R] Overgrowth GDC talk (Rosen) https://www.youtube.com/watch?v=LNidsMesxSE |
| Inertialization | Instead of cross-fading, switch to the target clip at once and decay the pose difference with a quintic curve that matches velocity; ~60 % cheaper than blended transitions in Gears of War 4 | Cheap, crisp transitions into reactions | [R] https://cdn.gearsofwar.com/thecoalition/publications/SIGGRAPH%202017%20-%20High%20Performance%20Animation%20in%20Gears%20ofWar%204%20-%20Supplemental.pdf |
| Physics blend (partial ragdoll) | Simulate bodies below a bone and blend their pose with animation by a weight curve; UE's PhysicalAnimation sample does location-specific hit reactions with impulses | Medium; needs a physics asset; tuning per bone | [R] https://dev.epicgames.com/documentation/unreal-engine/physics-driven-animation-in-unreal-engine |
| Driven ragdolls | Ragdolls that follow animation with motors and react to contacts; EA/Frostbite used them from sports to Star Wars, with tricks for animation follow, performance and bad poses | High; networking and pose-quality work | [R] https://gdcvault.com/play/1025210/Physics-Driven-Ragdolls-and-Animation |
| Dynamic motion synthesis | Full simulation of body, muscles and motor control generating reactions live (NaturalMotion Euphoria, GTA IV) | Very high; middleware-class effort | [R] https://web.archive.org/web/20100711084646/http:/www.naturalmotion.com/euphoria.htm |
| Motion matching | Search a mocap database each few frames for the clip that best matches the desired trajectory and current pose | Needs a large mocap set | [R] https://archive.org/stream/GDC2016Clavet/GDC2016-Clavet_djvu.txt |
| Learned motion matching | Neural replacement of the MM steps; memory no longer scales with data size | Needs ML pipeline | [R] https://doi.org/10.1145/3386569.3392440 |
| RL-tracked ragdoll (DReCon) | A self-balancing simulated character trained with RL to follow motion matching, recovering from unplanned pushes with its own motors | Research-grade; training infrastructure | [R] https://doi.org/10.1145/3355089.3356536 |

### 6.2 What fits this codebase

The Sentinel's animation is seek-driven clips on a rigid-armour, skinned-band rig with JSON-driven helper bones
(CLAUDE.md, "Player and the Sentinel"). There is no mocap database and no ML pipeline. Rapier is already present.
That points to the first three rows plus a narrow use of physics:

- **Balance and stepping**: procedural (capture point + foot placement), using the existing foot IK and contact data.
- **Upper-body reactions**: procedural springs + a small set of additive clips (8), entered by inertialization.
- **Loose parts** (cape, antennae, hoses): physics or spring secondary motion (the cape already has a cloth spec).
- **Knockdowns only**: optional partial physics later; never for the player's normal locomotion.

### For this game

1. Phase A (now): add a `HitOffset` layer in `logic/character/animation`: per impulse, set a target rotation on
   spine_01..03, neck and both shoulders proportional to J (cap 12 deg spine, 15 deg neck) [T], and drive it with
   critically damped springs at 5-7 Hz for the Sentinel (heavier, slower than a human's 8-10 Hz) [T]. The
   `sdk/camera` springs can serve as a model.
2. Phase A: implement inertialization for every transition into and out of hit reactions (quintic decay matching pose
   and velocity, Bollo); 0.1-0.15 s decay into reactions, 0.2-0.3 s out [T]. Bevy's `AnimationTransitions` cross-fades
   cost two evaluations; inertialization needs only the target plus a stored offset.
3. Phase A: capture-point stepping (sections 1-2) as a procedural foot-placement override on the locomotion layer,
   tested with proptests like the existing locomotion ones (step always lands inside reach; margin after step >= 0).
4. Phase B: secondary motion for loose parts (doc 01 section 12.3 item 7: 3-6 Hz, damping 0.3-0.5) receives the same
   impulses, so hits shake hoses and cape.
5. Phase C (optional, after enemies exist): a partial ragdoll for knockdowns only, using Rapier joints on a simplified
   12-15 body physics skeleton, blended back to an authored get-up by pose matching. Defer full active ragdoll /
   DReCon-style control: out of scope for the team size and tool chain.
6. Keep all of the above off the `GameState::Paused` path and inside `GameSet::Presentation` (or `Logic` for the
   classifier), like the rest of the character animation.

---

## 7. Proposed tuning file (sketch)

`assets/config/balance.ron` (type `BalanceTuning` in `sdk/assets/`, embedded + validated like the others) [T]:

```ron
(
    version: 1,
    com_height_m: 1.02,            // omega0 = sqrt(g / com_height)
    stance_margin_m: (forward: 0.15, back: 0.10, side: 0.17),
    hip_band_m: 0.05,              // margin below which the hip strategy blends in
    step_reach_m: 0.70,
    step_overshoot_m: 0.05,
    step_liftoff_s: 0.15,
    step_swing_s: 0.18,
    stumble_step_ratio: 0.7,       // each stumble step vs the previous
    response_delay_s: 0.10,        // visible counter-response after a hit
    reaction_tiers_ns: (tick: 30.0, flinch: 90.0, stagger: 200.0),
    poise: (threshold_ns: 250.0, decay_ns_per_s: 100.0, immunity_s: 0.8),
    hit_spring_hz: 6.0,
    hit_max_deg: (spine: 12.0, neck: 15.0, shoulder: 15.0),
)
```

---

## References (inline URLs above; listed for convenience)

1. Hof, Gazendam, Sinke (2005). The condition for dynamic stability. J Biomech. https://pubmed.ncbi.nlm.nih.gov/15519333/
2. Hof (2008). The 'extrapolated center of mass' concept suggests a simple control of balance in walking. https://www.sciencedirect.com/science/article/abs/pii/S0167945707000747
3. Pratt, Carff, Drakunov, Goswami (2006). Capture Point: a step toward humanoid push recovery. https://www.cs.cmu.edu/~cga/legs/Pratt_Goswami_Humanoids2006.pdf
4. Bruijn, van Dieen (2018). Control of human gait stability through foot placement. https://pmc.ncbi.nlm.nih.gov/articles/PMC6030625/
5. Yin, Loken, van de Panne (2007). SIMBICON. https://www.cs.ubc.ca/~van/papers/2007-siggraph-simbicon.pdf
6. Horak, Nashner (1986). Central programming of postural movements. https://doi.org/10.1152/jn.1986.55.6.1369
7. Diener, Horak, Nashner (1988). Influence of stimulus parameters on human postural responses. https://journals.physiology.org/doi/abs/10.1152/jn.1988.59.6.1888
8. Park, Horak, Kuo (2004). Postural feedback responses scale with biomechanical constraints. https://doi.org/10.1007/s00221-003-1674-3
9. Runge, Shupert, Horak, Zajac (1999). Ankle and hip postural strategies defined by joint torques. https://doi.org/10.1016/s0966-6362(99)00032-6
10. McIlroy, Maki (1996). Age-related changes in compensatory stepping. https://doi.org/10.1093/gerona/51a.6.m289
11. Do, Schneider, Chong (1999). Factors influencing the quick onset of stepping. http://www.cs.cmu.edu/~cga/falling/do.pdf
12. McIlroy, Maki (1996). Influence of destabilization on the temporal characteristics of "volitional" stepping. https://doi.org/10.1080/00222895.1996.9941730
13. Maki, McIlroy (2007). Cognitive demands and cortical control of human balance-recovery reactions. https://doi.org/10.1007/s00702-007-0764-y
14. Kosinski (2013). A literature review on reaction time. https://facultypsy.hope.edu/psychlabs/exp/reactiontime/docs/RT_Literature_Review.pdf
15. Woods et al. (2015). Factors influencing the latency of simple reaction time. https://doi.org/10.3389/fnhum.2015.00131
16. Proctor, Schneider (2018). Hick's law for choice reaction time: a review. https://doi.org/10.1080/17470218.2017.1322622
17. Eng, Winter, Patla (1994). Strategies for recovery from a trip in early and late swing. https://pubmed.ncbi.nlm.nih.gov/7705511/
18. Schillings et al. (2000). Muscular responses and movement strategies during stumbling over obstacles. https://doi.org/10.1152/jn.2000.83.4.2093
19. Eveld et al. (2021). On the basis for stumble recovery strategy selection. https://pmc.ncbi.nlm.nih.gov/articles/PMC8086400/
20. Jungbluth (2016). Anatomy of a hit reaction (Konsoll). https://confpad.io/conferences/konsoll-2016/anatomy-of-a-hit-reaction
21. Hit reaction animation guide (2026). https://nikoff.cc/resources/hit-reaction-animation-guide
22. Hit reaction animations: light, heavy, knockdown and death (2026). https://playermotion.games/playbook/hit-reaction-animations
23. Game Creator Melee: Reactions. https://docs.gamecreator.io/melee/reactions/
24. Bollo (2017). High performance animation in Gears of War 4 (supplemental). https://cdn.gearsofwar.com/thecoalition/publications/SIGGRAPH%202017%20-%20High%20Performance%20Animation%20in%20Gears%20ofWar%204%20-%20Supplemental.pdf
25. Epic Games. Physics-driven animation. https://dev.epicgames.com/documentation/unreal-engine/physics-driven-animation-in-unreal-engine
26. Sachania. Physics driven ragdolls and animation at EA (GDC). https://gdcvault.com/play/1025210/Physics-Driven-Ragdolls-and-Animation
27. NaturalMotion euphoria (archived). https://web.archive.org/web/20100711084646/http:/www.naturalmotion.com/euphoria.htm
28. Clavet (2016). Motion matching and the road to next-gen animation (GDC). https://archive.org/stream/GDC2016Clavet/GDC2016-Clavet_djvu.txt
29. Holden et al. (2020). Learned motion matching. https://doi.org/10.1145/3386569.3392440
30. Bergamin, Clavet, Holden, Forbes (2019). DReCon. https://doi.org/10.1145/3355089.3356536
31. Rosen. Animation Bootcamp: an indie approach to procedural animation (GDC). https://www.youtube.com/watch?v=LNidsMesxSE
32. Directional additive hit animations (Epic forum). https://forums.unrealengine.com/t/how-to-do-directional-additive-hit-animations/2063951
