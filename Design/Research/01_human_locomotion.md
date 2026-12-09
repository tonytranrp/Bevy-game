# 01 - Human locomotion: numbers for the Sentinel

Research input for locomotion clips (Blender), procedural layers (foot IK, lean, head) and controller tuning.
Subject: the Sentinel, 1.857 m armoured humanoid robot, rigid armour on a skinned leg rig with single-axis
hip/knee/ankle hinges.

Conventions used throughout:

- **Stride** = one full gait cycle (left contact to next left contact) = 2 steps. **Cadence** = steps/min = 120 x stride frequency (Hz).
- Joint angles are sagittal. Hip: flexion +, relative to the pelvis. Knee: 0 = straight, flexion +. Ankle: 0 = foot at 90 deg to the shank, dorsiflexion +, plantarflexion -.
- Gait-cycle percentages start at initial contact (IC) of the reference foot.
- **[M]** = measured value from the cited study. **[R]** = value read off a published figure (about +/-3 deg or +/-2 % accuracy). **[D]** = derived here from formulas or physics. **[T]** = rule of thumb or game-practice value, not measured.
- Bracketed numbers point to the reference list at the end.

---

## 1. Gait cycle anatomy

### 1.1 Walking (about 1.2-1.4 m/s)

Perry & Burnfield divide the walking cycle into eight phases [1]. Novacheck measured toe-off (TO) at 62 % at 1.2 m/s [5].

| Phase | % of cycle | Event at start | Notes |
|---|---|---|---|
| Loading response (LR) | 0-12 | Initial contact (heel) | First double support. Knee flexes to 15-20 deg; ankle plantarflexes about 5-10 deg under heel rocker control [1] |
| Mid stance (MSt) | 12-31 | Opposite toe-off | Single support. The COM vaults over the stance leg (inverted pendulum) and peaks in height here [15] |
| Terminal stance (TSt) | 31-50 | Heel rise | Hip reaches peak extension (about 10 deg); ankle reaches peak dorsiflexion (about 10 deg) [1] |
| Pre-swing (PSw) | 50-62 | Opposite IC | Second double support. Push-off; knee flexes passively to about 35-40 deg [1] |
| Initial swing (ISw) | 62-75 | Toe-off | Knee reaches its peak of about 60-65 deg near 70-73 % (foot clearance) [1][5] |
| Mid swing (MSw) | 75-87 | Swing foot passes stance foot | Hip flexes to about 30-35 deg |
| Terminal swing (TSw) | 87-100 | Tibia vertical | Knee extends to about 0-5 deg before IC; hamstrings decelerate the leg |

Stance is 60-62 % of the cycle and swing 38-40 %. Double support is two periods of about 10-12 % each [1][5]. Stance shrinks and double support shrinks as walking speed rises. At the walk-run transition, double support reaches zero (stance = 50 %) [5].

### 1.2 Running and sprinting

Running has no double support. Instead it has two **double-float** periods, at the start and end of swing, when neither foot touches the ground [5]. Novacheck splits the running cycle into absorption (swing reversal -> IC -> stance reversal) and generation (stance reversal -> TO -> swing reversal) [5].

| Condition (Novacheck [5]) | Speed | Stance % (TO) | Swing % | Each double float | Cycle time [R] |
|---|---|---|---|---|---|
| Walk | 1.2 m/s | 62 | 38 | -- (double support about 12 % each) | about 1.0-1.1 s |
| Run | 3.2 m/s | 39 | 61 | about 11 % | about 0.7 s |
| Sprint | 3.9 m/s | 36-37 | 63-64 | about 13-14 % | about 0.6-0.65 s |
| Elite sprint (Mann & Hagy data) | 9.0 m/s | 22 | 78 | about 28 % | about 0.45 s |

Contact type changes with speed. About 80 % of distance runners strike with the rearfoot; sprinters strike with the forefoot, and the heel may never touch the ground [5]. Faster running comes mainly from shorter contact time. Weyand et al. found that swing time did not vary (P = 0.18) across runners whose top speeds ranged from 6.2 to 11.1 m/s; faster runners instead applied more force per unit of body weight during a shorter contact [9].

---

## 2. Speed relationships and the Sentinel's numbers

### 2.1 Core relations

| Relation | Value | Source |
|---|---|---|
| Preferred (comfortable) walking speed | Means of 1.34-1.43 m/s for men aged 20-59 (meta-analysis of 23 111 subjects) | [M] Bohannon & Andrews 2011 [10] |
| Froude number | Fr = v^2 / (g L), L = hip height (leg length) | Alexander 1984 [2]; Kram et al. 1997 [3] |
| Walk-run transition | Fr about 0.5 across leg lengths and in reduced gravity | [M] Kram et al. 1997 [3] |
| Walk-run transition, absolute | Preferred 2.06 m/s; energetically optimal 2.24 m/s | [M] Hreljac 1993 [4] |
| Theoretical walking ceiling | Fr = 1: gravity can no longer hold an inverted pendulum on the ground. Race walkers exceed it only with special technique | [D] from the inverted-pendulum model [3][15] |
| Relative stride length (cross-species fit) | lambda / L = 2.3 Fr^0.3 | Alexander 1976 / 1984 [2][6] |
| Walking step length vs speed | Step length proportional to v^0.42, so cadence is proportional to v^0.58 | Grieve's data, reproduced by Kuo's model [7] |
| Distance running, 3.15-4.12 m/s | Stride frequency rose only 4 % while stride length rose 28 %. Body dimensions predicted individual values poorly (r <= 0.36) | [M] Cavanagh & Kram 1989 [8] |
| Running above about 7 m/s | Stride length plateaus; further speed comes from stride frequency | [M] Dorn et al. 2012 [11] |
| Size scaling | At equal Fr: lengths scale with L, times with sqrt(L/g), frequencies with sqrt(g/L) | Hof 1996 [12] |

The design consequence: **in walking, about half of a speed change comes from cadence. In running at 3-4 m/s, almost all of it comes from stride length.** This decides how much playback-rate scaling is allowed (Section 11).

### 2.2 Sentinel scaling, step by step [D]

- Leg (hip) length: L = 0.530 H (Winter's anthropometric proportions [13]) = 0.530 x 1.857 = **0.984 m**.
- sqrt(g L) = sqrt(9.81 x 0.984) = **3.107 m/s**, so Fr = v^2 / 9.655.
- Walk-run transition at Fr 0.5: v = sqrt(0.5 x 9.655) = **2.20 m/s**. Check: Hreljac's 2.06 m/s for typical adults (L about 0.90 m), scaled by sqrt(0.984 / 0.90), gives 2.15 m/s.
- Walking ceiling at Fr 1: **3.11 m/s**.
- Equivalent speed for a typical adult man (L = 0.93 m, the mean leg length in Dorn et al. [11]): v_human = v_Sentinel x sqrt(0.93 / 0.984) = **0.972 v**.

Two models give the stride lengths:

- **Model A (Alexander):** lambda = 2.3 x 0.984 x Fr^0.3 = 2.263 Fr^0.3. It is good for walking but under-predicts human running strides above about 3 m/s (it is a cross-species fit).
- **Model B (empirical running frequencies):** stride frequency of about 1.35 Hz for jogging, about 1.43-1.47 Hz at 3-4 m/s (Novacheck's 3.2 m/s cycle of about 0.7 s; Cavanagh & Kram's nearly constant frequency [5][8]), rising to about 1.9-2.0 Hz near a recreational runner's top speed (Dorn's frequency-driven regime [11]; Weyand's constant swing time plus contact times of about 0.12 s [9]). Each value is multiplied by 0.97 for the Sentinel's longer leg (Hof scaling [12]).

The table uses Model A for walking and Model B for running.

| Speed (m/s) | Fr | Gait | Model A stride (m) | **Chosen stride (m/cycle)** | **Cycle (s)** | Stride freq (Hz) | **Cadence (steps/min)** |
|---|---|---|---|---|---|---|---|
| 1.2 | 0.15 | walk | 1.28 | **1.28** | **1.07** | 0.94 | **113** |
| 1.5 | 0.23 | brisk walk | 1.46 | **1.46** | **0.97** | 1.03 | **123** |
| 2.5 | 0.65 | jog (above walk-run transition) | 1.99 | **1.88** | **0.75** | 1.33 | **160** |
| 4.0 | 1.66 | run (walking impossible, Fr > 1) | 2.63 | **2.80** | **0.70** | 1.43 | **171** |
| 6.0 | 3.73 | fast run | 3.36 | **3.75** | **0.625** | 1.60 | **192** |
| 7.5 | 5.83 | sprint | 3.84 | **4.00** | **0.533** | 1.875 | **225** |

Individual humans vary about +/-10 % around these values (Cavanagh & Kram [8]). Treat the chosen column as the centre of an acceptable band. Cross-check: classic animation timing puts a natural walk "on 12s" (2 steps/s = 120 steps/min at 24 fps) [50] [T], which agrees with the 113-123 steps/min walking rows.

### 2.3 What the current clips and speeds mean

| Item | Value | Diagnosis [D] |
|---|---|---|
| Authored walk: 0.715 m/cycle at 0.54 m/s | 1.32 s cycle, 91 steps/min, Fr 0.03 | A realistic slow **stroll**: Model A predicts 0.79 m at this speed. Valid only for about 0.4-0.7 m/s |
| Authored run: 2.05 m/cycle at 2.46 m/s | 0.83 s cycle, 144 steps/min, Fr 0.63 | A realistic **slow jog**, with a slightly long, low-cadence stride (which reads well as heavy). Valid for about 2.2-3.0 m/s |
| Game "walk" at 4.0 m/s | Fr 1.66 | **Not a walk.** It exceeds the Fr = 1 walking ceiling (3.11 m/s for this leg). It equals a human running at about 3.9 m/s (a 4:17 min/km pace): a moderate **run**, faster than a jog (jogging is about 2.2-3.0 m/s) |
| Game sprint at 7.5 m/s | Fr 5.83 | Equals a human at about 7.3 m/s: a hard sprint near the top speed of a fit non-sprinter (Weyand's sample: 6.2-11.1 m/s top speeds [9]) |
| Walk clip at 4.0 m/s | Play rate 7.4x | 671 steps/min. Unusable |
| Run clip at 4.0 m/s | Play rate 1.63x | 234 steps/min, which is sprint cadence. Far outside a +/-25 % clamp (Section 11) |
| Run clip at 7.5 m/s | Play rate 3.05x | 439 steps/min. Unusable |

The clips each need to match their game speed:

- **4.0 m/s "Run":** about **2.8 m/cycle, 0.70 s, 171 steps/min**. The acceptable band is 2.6-3.0 m and 160-185 steps/min.
- **7.5 m/s "Sprint":** about **4.0 m/cycle, 0.53 s, 225 steps/min**. The acceptable band is 3.8-4.2 m and 210-235 steps/min.
- **True walk (recommended addition):** **1.46 m/cycle at 1.5 m/s, 0.97 s, 123 steps/min**.

Rename the game's 4.0 m/s state from walk to **run**. Keep the existing stroll clip as `walk_slow` and the existing run clip as `jog`.

---

## 3. Joint kinematics: keyframe targets

### 3.1 Walking, about 1.3 m/s (normative curves [1][13], rounded) [R]

| % cycle | 0 | 10 | 20 | 30 | 40 | 50 | 60 | 70 | 80 | 90 | 100 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Hip flex (deg) | 30 | 27 | 18 | 8 | -2 | -10 | -2 | 18 | 30 | 33 | 30 |
| Knee flex (deg) | 5 | 17 | 13 | 6 | 4 | 10 | 36 | 60 | 45 | 15 | 5 |
| Ankle (deg) | 0 | -7 | 3 | 6 | 9 | 8 | -15 | -10 | -2 | 0 | 0 |

Key peaks to hit exactly:

| Joint | Peak | Timing |
|---|---|---|
| Knee | 15-20 deg (loading response) | 12-15 % |
| Knee | Minimum, about 3-5 deg | about 40 % |
| Knee | 60-65 deg (swing) | 70-73 % |
| Hip | Extension about 10 deg | about 50 % |
| Hip | Flexion about 33-35 deg | about 85-90 % |
| Ankle | Dorsiflexion about 10 deg | about 45 % |
| Ankle | Plantarflexion about 15-20 deg | 62-65 % |

[1][5]

### 3.2 Running, 3.2 m/s (Novacheck Figs. 5-6, read off; TO at 39 %) [R]

| % cycle | 0 | 10 | 20 | 30 | 40 | 50 | 60 | 70 | 80 | 90 | 100 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Hip flex, relative to pelvis (deg) | 45 | 38 | 25 | 10 | -8 | -5 | 15 | 38 | 53 | 52 | 45 |
| Knee flex (deg) | 25 | 38 | 44 | 34 | 25 | 45 | 75 | 90 | 80 | 45 | 25 |
| Ankle (deg) | 10 | 24 | 25 | 5 | -17 | -18 | -5 | 8 | 10 | 8 | 10 |

Novacheck's text values [5]:

- Stance knee flexes to about **45 deg** during absorption, then extends to an average of **25 deg** in propulsion. Lehman's summary of the same data gives about 25 deg at contact [5][14].
- Swing knee peaks at about **60 deg walking, 90 deg running, 105 deg sprinting, up to 130 deg** for an elite sprinter at full speed.
- In running, hip extension peaks at about TO. The hip **extends during the second half of swing** before contact, so the foot does not land too far ahead of the COM (which would brake the runner).

### 3.3 Sprint at 7.5 m/s (key events; interpolated between Novacheck's 3.9 m/s sprint and 9.0 m/s elite data [5]) [D]

| Event | % cycle | Hip | Knee | Ankle |
|---|---|---|---|---|
| IC (forefoot, under or just ahead of the COM) | 0 | 45-50 | 25-30 | 0 to -5 |
| Stance knee peak | about 8-10 | 35 | 35-40 | +15 |
| Toe-off | **26-28** | -10 to -15 | 20-25 | -25 to -30 |
| Swing knee peak | 60-65 | 40-50 | **115-125** | -5 |
| Hip flexion peak (high knee) | 75-80 | **65-75** | 70-90 | 0 |
| Late-swing hip extension ("pawing") | 90-100 | 45-50 | 30-40 | 0 |

### 3.4 Pelvis, trunk, COM

| Quantity | Walking | Running (about 3-4 m/s) | Source |
|---|---|---|---|
| Pelvic tilt (anterior, mean / range) | about 10-12 / about 4 deg | about 18-22 / about 5 deg; more forward tilt with speed | [R] [5] Fig. 5 |
| Pelvic obliquity | about +/-4-5 deg; the swing side drops in stance | about +/-5-6 deg | [R] [5] |
| Pelvic rotation (transverse) | about +/-5-7 deg, pelvis forward at IC to lengthen the step | about +/-8-10 deg, maximum internal rotation in mid-swing; the pelvis has rotated back by IC | [R] [5] |
| Vertical COM excursion | **2.7 cm at 0.7 m/s -> 4.8 cm at 1.6 m/s** | COM **drops about 7.3 cm** in the first half of stance (near the transition speed); typical oscillation 6-10 cm | [M] Orendurff 2004 [16]; [M] Lee & Farley 1998 [15] |
| COM timing | Highest at mid stance, lowest in double support | Lowest at mid stance, highest in mid float | [15] |
| Medio-lateral COM sway | **7.0 cm at 0.7 m/s -> 3.9 cm at 1.6 m/s** (less sway when faster) | Small. A slight arm crossover reduces it | [M] [16]; Hinrichs 1987 [17] |
| Trunk forward lean, steady speed | about 0-5 deg | about 5-10 deg, increasing with speed | [5] [T] |
| Trunk lean, accelerating | -- | Whole-body lean of about atan(a/g); a deep forward lean on the first sprint steps | Kugler & Janshen 2010 [18]; Nagahara 2014 [19] |

Lee & Farley's key contrast [15]: the leg compresses by similar amounts in walking (0.091 m) and running (0.123 m). Yet the COM rises 3.1 cm in early walking stance and falls 7.3 cm in early running stance. The difference comes mostly from the leg's sweep angle (30.4 deg walking vs 19.2 deg running). The pelvis keyframes must reflect this: **walking pelvis high at mid stance, running pelvis low at mid stance.**

Sentinel scaling: at equal Fr, multiply these excursions by L_S / L_h (about 1.06). The Sentinel's 1.5 m/s walk should bob about 4.5-5 cm; its 4.0 m/s run about 6-8 cm (see Section 10 for a heavy variant).

---

## 4. Arm swing

Murray et al. measured 30 men at free and fast walking speeds [20]:

| Measure | Free speed | Fast speed |
|---|---|---|
| Shoulder total sagittal excursion | **32 +/- 11 deg** | **40 +/- 13 deg** |
| Elbow total excursion | **30 +/- 11 deg** | **41 +/- 13 deg** |
| Peak elbow flexion (forward swing) | **47 +/- 11 deg** | **55 +/- 12 deg** |
| Peak elbow extension (back swing) | 17 +/- 8 deg | 15 +/- 8 deg |

Timing and character of the swing:

- **Phase:** shoulder and elbow reach maximum flexion (arm forward) within 0.05 s of **contralateral** heel strike in 173 of 180 observations. They reach maximum extension (arm back) at **ipsilateral** heel strike. So the arm swings with the opposite leg [20].
- Faster walking increased elbow excursion mainly by more flexion on the forward swing [20].
- Arm swing is the most variable gait component between people, so a "personality" amplitude is legitimate [20].
- Arm swing is largely passive and costs little; holding the arms still costs 12 % more energy and raises the vertical ground-reaction moment by 63 % [21][22].
- **Running:** the elbow is held flexed, about 80-100 deg [T], with a smaller excursion around that mean. The arms mainly cancel the legs' vertical angular momentum, and the upper trunk counter-rotates with them [17]. A slight crossover in front of the body is normal and reduces lateral COM motion [17]. The arms contribute about 5-10 % of vertical lift, more at higher speed [17].

Sentinel targets:

| Gait | Shoulder | Elbow |
|---|---|---|
| Walk 1.5 m/s | +/-17 deg about a slightly flexed mean | Oscillating 15 -> 50 deg |
| Run 4.0 m/s | +/-30 deg | 85-95 deg mean, +/-15 deg |
| Sprint 7.5 m/s | +/-45 deg | 75-100 deg |

[T, extrapolated from [17][20]]. Pauldrons must clear about 60 deg of shoulder flexion at the sprint.

---

## 5. Starts, stops, turns, accelerations

### 5.1 Starts and acceleration

| Fact | Value | Source |
|---|---|---|
| Walking initiation | Adults reach steady progression velocity by the end of the first step | [M] Brenière & Do 1986 [23] |
| Walking initiation, energetic criterion | Steady state by the end of 3 full steps | [M] Miller & Verstraete 1996 [24] |
| Acceleration posture | Propulsive force direction is set by body lean at toe-off (r = 0.93). Faster accelerators achieve more lean through a more posterior foot plant or a longer contact | [M] Kugler & Janshen 2010 [18] |
| Sprint acceleration | Three sections. Early: deep forward lean, foot behind the COM, rising step frequency. Later: posture becomes upright, foot ahead of the COM | [M] Nagahara 2014 [19] |
| Lean rule | To accelerate at a with no net body rotation, the ground force must tilt by atan(a/g): 2.5 m/s^2 -> 14 deg, 3.6 -> 20 deg, 6 -> 31 deg | [D] |

### 5.2 Stops

Planned stops use two mechanisms: a **smaller push-off in the last stance**, then **larger braking forces** at the final foot placement. There is a short window in the cycle where the decision to take one more step is made [25]. In a stop animation the character should therefore reduce push-off one step early. Walking stops finish within 1-2 steps; running stops from 4 m/s within 2-3 steps [T].

### 5.3 Turns

Hase & Stein [26] found two strategies for quick turns while walking:

- **Spin turn:** turn toward the side of the front (braking) foot, pivoting on it. The base of support is narrow, so it is less stable.
- **Step turn:** turn away from the front foot. Weight shifts to it, the other hip rotates externally and steps into the new heading. The base is wide and stable; some subjects used it at every phase of the cycle.

In both, foot placement and trunk rotation change **within one step** of the cue, and the walking rhythm is usually not reset. Trunk yaw is controlled from the stance leg, with pelvis elevation by gluteus medius [26].

Banking on a curve [D]: tan(theta) = v^2 / (g r).

| v (m/s) | r (m) | Lean theta (deg) |
|---|---|---|
| 1.5 | 1 / 2 | 12.9 / 6.5 |
| 4.0 | 2 / 4 / 8 | 39.2 / 22.2 / 11.5 |
| 7.5 | 6 / 10 / 20 | 43.7 / 29.8 / 16.0 |

Chang & Kram found that sprint speed falls on curves of 1-6 m radius. The **inside leg** produces lower peak forces than the outside leg, so curves are limited by leg mechanics, not only by friction [27]. Turn-in-place: 90 deg in about 2 steps (0.6-0.8 s), 180 deg in about 3-4 steps (1.0-1.3 s), with the head and eyes leading the trunk and the trunk leading the pelvis [T].

---

## 6. Crouching and crouch-walking

Grasso et al. compared erect, knee-flexed, and knee-plus-trunk-flexed walking [28]:

- Segment elevation-angle waveforms keep their shape.
- Phase coupling between thigh, shank and foot shifts.
- Ground forces become intermediate between walking and running.
- EMG rises in all muscles.

Bent-hip, bent-knee walking costs about 50 % more total metabolic energy, and locomotor cost nearly doubles [29]. Humans crouch-walk slowly and briefly.

Sentinel crouch targets [D from segment lengths [13]: thigh 0.245 H = 0.455 m, shank 0.246 H = 0.457 m, ankle height 0.039 H = 0.072 m]:

| Pose | Hip flex | Knee flex | Trunk fwd | Hip height | Pelvis drop |
|---|---|---|---|---|---|
| Stand | 0 | 0 | 0 | 0.98 m | 0 |
| Crouch (thigh 40 deg, shank 30 deg from vertical) | 60-65 | 70 | 25-35 | about 0.82 m | **about 0.17 m** |
| Deep crouch (thigh 50 deg, shank 40 deg) | 75-85 | 90 | 35-45 | about 0.72 m | **about 0.27 m** |

Crouch-walk at **1.1 m/s**. Using an effective leg of about 0.80 m, Fr = 0.15. Model A then gives **1.05 m/cycle, 0.95 s, 126 steps/min**. During the cycle:

- Knee range: about 50 deg (stance) to 95 deg (swing).
- Vertical bob: about 2-3 cm.
- Longer double support (wide, cautious base) [T].

---

## 7. Jumping and landing

### 7.1 Take-off (countermovement jump, CMJ)

From one 1.8 m athlete's force-plate record (McMahon et al., Fig. 3 / Fig. 5, read off) [30]:

| Phase | Duration / value |
|---|---|
| Unweighting (start of dip) | about 0.42 s |
| Braking (dip decelerates to the bottom) | about 0.18 s. A second athlete, in a faster CMJ: 0.087-0.104 s, with 0.53-0.58 s from onset to take-off |
| Propulsion | about 0.30 s |
| COM lowering at the bottom | about 0.45-0.5 m ("preferred depth") |
| Take-off velocity | about 2.6 m/s -> flight about 0.53 s -> COM rise about 0.34 m |
| Landing (touchdown to zero velocity) | about 0.57 s, peak force about 4.3 x body weight |

Bobbert et al. explain why CMJ beats a squat jump by about 3.4 cm: the countermovement lets muscles build force before shortening, not mainly elastic recoil [31].

**Animation implications:**

- The full human CMJ takes 0.55-0.9 s, far too long for game input.
- Games compress the dip to 0.1-0.15 s and spend their weight budget on follow-through instead. Cooper's Assassin's Creed III breakdown puts the emphasis on follow-through on landing, plus technology to keep it from hurting responsiveness [32].
- Flight posture: knees tuck slightly at the apex (hip about 30-45 deg, knee about 45-60 deg) and extend toward the ground before touchdown [T].

### 7.2 Landing

| Measurement | Value | Source |
|---|---|---|
| Soft vs stiff landing from 0.59 m | Peak knee flexion 117 deg vs 77 deg. Muscles absorb 19 % more energy when soft. Absorption shares: ankle 44 %, knee 34 %, hip 22 % | [M] DeVita & Skelly 1992 [33] |
| Drop height -> impact speed | 0.32 m -> 2.5 m/s; 0.62 m -> 3.5 m/s; 1.03 m -> 4.5 m/s | [M] Zhang et al. 2000 [34] |
| Knee eccentric work | 1.21 -> 1.63 -> 2.26 J/kg over those three heights. Strategy shifts from ankle to hip as height rises | [M] [34] |
| Peak vertical GRF (soft 0.32 m -> stiff 1.03 m) | About 19 -> 52 N/kg (about 2 -> 5.3 x body weight) | [M] Zhang et al. 1996 abstract [34b] |

Landing tiers derived from these data (v = sqrt(2 g h)) [D/T]:

| Tier | Impact speed | Drop | Peak knee | Recovery (blocks input) |
|---|---|---|---|---|
| Light | < 3.0 m/s | < 0.46 m (covers a normal 0.45 m jump) | 30-50 deg | 0.10-0.15 s, additive only |
| Medium | 3.0-4.5 m/s | 0.46-1.03 m | 70-95 deg | 0.25-0.35 s; cancellable by movement after 0.15 s |
| Heavy | 4.5-7.0 m/s | 1.03-2.5 m | 100-120 deg, hand optional | 0.5-0.8 s |
| Hard / damage | > 7.0 m/s | > 2.5 m | Full crouch / knee-and-hand | 0.8-1.2 s |

Heavy, armoured characters are conventionally animated with:

- a longer, deeper **settle** after landings and stops;
- a held contact pose of 2-4 frames;
- a delayed upper body (head and shoulders arrive 2-4 frames after the pelvis);
- camera impulse on impact.

Anticipation is kept short for responsiveness [32][T].

---

## 8. Slopes, stairs, uneven ground

- **Slopes:** Lay et al. tested -21, -8.5, 0, +8.5 and +21 deg at the same self-selected speed [35]:
  - Uphill: postural changes raise the limb for toe clearance and heel strike and lift the body. Support moment rises mainly through the **hip extensors**.
  - Downhill: control of the body's descent. Support moment rises mainly through the **knee extensors**.
  - The authors conclude that the three tasks use different control strategies [35].
  - Geometric rule [D/T]: at contact, uphill adds about +slope deg of hip flexion and ankle dorsiflexion. Downhill adds 10-20 deg of knee flexion in loading and a more upright to slightly backward trunk. Uphill lean is about 0.5-1 x slope angle forward.
- **Stairs:** Riener et al. studied inclinations of 24, 30 and 42 deg [36]:
  - The forefoot lands first in both ascent and descent.
  - Gait timing barely changes with inclination; joint powers change a lot.
  - Protopapadaki et al. (18 cm rise, 28.5 cm tread) [37] measured peak knee flexion of **98.6 deg ascending / 90.3 deg descending**. Hip flexion was about 28 deg greater ascending. Descent needs about 10 deg more ankle dorsiflexion and 9 deg more plantarflexion. Cycle time was **1.45 s up / 1.32 s down**, and ascent speed **0.49 m/s**.
- **Uneven ground:** walkers in rough terrain fixate footholds about two steps ahead [38]. Foot placement is chosen ahead of time, so a procedural "look at next foothold" head bias is human-like.

---

## 9. Head and gaze stabilisation

| Fact | Value | Source |
|---|---|---|
| Head pitch in space | Stabilised around earth-horizontal. Maximum rotation < 20 deg even in hopping; angular velocity < 140 deg/s | [M] Pozzo et al. 1990 [39] |
| Head vertical translation across tasks | 1-25 cm, at 0.4-3.5 Hz | [M] [39] |
| Walking 0.6-2.2 m/s | Head bob frequency 1.4 -> 2.5 Hz, about 2.0 Hz between 0.8 and 1.8 m/s | [M] Hirasaki 1999 [40] |
| Compensation | Above 1.2 m/s, head pitch compensates vertical head translation. It points the head at a **fixation point about 1 m ahead**, invariant with speed | [M] [40] |

Implications:

1. **Procedural head:** counter-pitch the head by atan(dy_head / 1.0 m). With a +/-2.5 cm bob this is about +/-1.4 deg [D]. Cap residual world-space head pitch noise at about +/-3 deg. Yaw leads turns: head first, then trunk, then pelvis [T]. On rough ground, bias look-down toward the footfall two steps ahead [38].
2. **Third-person camera:** the human visual system cancels bob, so a camera locked to the head or pelvis looks wrong. Follow a low-passed COM or pelvis point. Pass at most about 20-30 % of the vertical bob, at step frequency (2 Hz walk, 2.9 Hz run, 3.75 Hz sprint), and no pitch bob [T]. This fits the existing critically damped camera springs (`Design/GAME-Camera.md`).

---

## 10. Weight and scale: making a heavy robot read as heavy

- **Dynamic similarity:** two bodies of the **same size** moving at the same Fr move alike regardless of mass, if their strength-to-weight ratio is also similar [2][3][12]. A 1.857 m robot should therefore **not** be slowed in time. Slowing time reads as **giant**, not heavy. Pacific Rim's 250 ft Jaegers had to be slowed by physics, and ILM cheated them faster for excitement [41].
- **What actually changes with more mass and the same strength:** a lower force-to-weight ratio.
  - Weyand: top speed is set by force per body weight, not by leg-swing speed [9]. A heavy robot therefore runs with **shorter flight and longer contact**.
  - McMahon et al.'s "Groucho running" (deliberate extra knee flexion) lengthens contact and reduces vertical bounce, at a higher energy cost [42]. It is a good template for a powerful, grounded run.
- **Sentinel heavy deltas** (apply to the clips in Section 12) [D/T]:

| Parameter | Human value | Sentinel |
|---|---|---|
| Run duty factor (stance %) | 36-39 % [5] | **40-42 %** |
| Stance knee peak (run) | about 45 deg [5] | **50-55 deg** |
| Vertical bob (run, 4 m/s) | 6-10 cm [15] | **5-6 cm**, with a sharper dip at contact |
| Cadence | Table 2.2 | -0 to -5 % (stay inside the band) |
| Jump height | about 0.35-0.45 m [30] | **0.45 m max** |
| Landing settle | Section 7.2 | Upper tier per drop height |

- **Overlap and follow-through:** real rigid armour does not wobble. Weight shows through:
  - delayed head and arms;
  - a pelvis dip on contact (1-2 cm over 2-3 frames);
  - the cape (already cloth-simulated);
  - only intentionally loose parts (pouches, cables, antennae), each driven by a damped spring at 3-6 Hz with damping ratio 0.3-0.5 [T].
- **Games with convincing heavy characters** [T]: Gears of War's lowered, hunched "roadie run" with camera shake; Titanfall's titans, whose footfall impacts and camera judder carry the weight; Dark Souls, where equip load changes roll recovery visibly. These are observations, not measurements.

---

## 11. Game techniques for foot sliding and short strides

| Technique | What it is | Data needed | Pitfalls |
|---|---|---|---|
| **Speed-synced playback** | Play rate = v_game / v_clip | Each clip's root speed (stride / cycle) | Changes cadence. Runners barely change cadence between 3 and 4 m/s [8], so large rate changes look wrong. Unreal's `SetPlayrateToMatchSpeed` / distance matching default clamp is **[0.75, 1.25]**, and its documentation recommends Stride Warping for the rest [43]. Practice [T]: about +/-15 % unnoticed, +/-25 % acceptable in walking, tighter (+/-15 %) for runs |
| **Blend space (1D speed, 2D speed x direction)** | Weighted blend of phase-aligned cycles | Sync markers on foot contacts; clip speeds | Blending clips of different cadence without phase sync gives foot skating and double steps. Blending across the walk-run transition gives a hybrid with impossible duty factor; crossfade there instead |
| **Stride warping** | Scales foot (IK target) displacement along the movement direction, adjusting pelvis height so legs do not over-extend | IK foot bones, thigh bone, a warp scale = v_game / (v_clip x play_rate) | Large scales (> about 1.3) hyper-extend knees or show floating swing. Clamp, and lower the pelvis when stretching [43] |
| **Orientation warping** | Rotates the lower body to the velocity direction and counter-twists the spine to keep facing | Root-motion direction vs capsule velocity | With 4- or 8-way clips it should only cover the remainder (at most 45 / 22.5 deg). Over-rotation causes crossed legs [43] |
| **Distance matching** | Drives start, stop and pivot clips by distance (to target or travelled) instead of time | A per-clip root-distance curve; predicted stop point from the controller's deceleration | Ignores the phase of the previous cycle (UE docs). Needs a deterministic stop distance, so the controller deceleration must be known [43][44] |
| **Foot locking (plant)** | During stance, pins the foot to its world contact point, then blends it out before lift-off | Contact curves (IC/TO frames per foot) from clip analysis | Lock windows must end before heel rise, or the toe drags. Unlock blend 2-4 frames [T]. Johansen's "footbase" (combined heel and toe constraint) handles heel-roll [45] |
| **Two-bone IK on slopes and steps** | Raycast under each foot; solve hip-knee-ankle to reach the surface; align the foot to the normal | Raycasts, leg chain, knee pole | The Sentinel's single-axis knees suit analytic two-bone IK with a fixed hinge plane. Clamp ankle alignment (about +/-25-30 deg) [T]. Filter target heights to avoid jitter |
| **Pelvis height adjustment** | Lowers the pelvis so the lower foot can reach | IK results per foot | Lower by max(required drop), smoothed (about 0.1 s). Never raise above the animated height. Combine with stride warping [43][45] |
| **Lean / bank layer** | Additive pelvis and spine roll and pitch from acceleration | Controller acceleration | Pitch = k atan(a_long / g); roll = k atan(a_lat / g). k about 0.5-0.8, clamped (Section 12) |
| **Motion matching** | Picks the best frame from a large clip database by trajectory and pose features | Hours of mocap or long dances; feature database | Large data and authoring cost; excellent fidelity (For Honor) [46][47][48]. Overkill until there is a mocap pipeline |
| **Procedural, curve-driven locomotion** | Few key poses interpolated by phase and speed, with physics-like springs | Key poses | Very cheap; strong weight feel when tuned (Overgrowth [49]) |

---

## 12. Recommendations for the Sentinel

### 12.1 Clips to author (60 fps recommended so short cycles keep enough frames)

Contact timings come from Sections 1-3, with the heavy deltas from Section 10.

| Clip | Speed (m/s) | Stride (m/cycle) | Cycle (s) | Cadence (steps/min) | Key poses / notes |
|---|---|---|---|---|---|
| `idle` | 0 | -- | 3-5 s loop | -- | Knees 5-10 deg, weight shift |
| `walk_slow` (existing) | 0.54 | 0.715 | 1.32 | 91 | Keep for 0.3-0.8 m/s |
| **`walk`** (new) | **1.5** | **1.46** | **0.97** | **123** | Stance 61 %. Contact: hip 30, knee 5, ankle 0. Loading knee 17. Mid stance pelvis **high**. TO at 61 %, knee 36. Swing knee 60 at 71 %. Bob 4.5-5 cm. Arms: shoulder +/-17, elbow 15-50 (Sections 2.2, 3.1, 3.4, 4) |
| `jog` (existing run) | 2.46 | 2.05 | 0.83 | 144 | Valid 2.2-3.0 m/s (Section 2.3) |
| **`run`** (new, default) | **4.0** | **2.80** | **0.70** | **171** | Stance **40 %** (heavy). Contact knee 25. Stance knee peak **50**. Mid stance pelvis **low**. Swing knee 90-95. Hip peak 53. Pelvis tilt +8 deg vs walk. Trunk 8-10 deg forward. Bob 5-6 cm. Elbows 90 (Sections 2.2, 3.2, 10) |
| **`sprint`** (new) | **7.5** | **4.00** | **0.533** | **225** | Forefoot contact under the COM. Stance **28-30 %**. Swing knee 115-125. Hip flex 65-75. Trunk 10 deg. Arms +/-45 (Sections 2.2, 3.3) |
| `crouch_idle` / `crouch_walk` | 0 / 1.1 | -- / 1.05 | -- / 0.95 | -- / 126 | Pelvis -0.17 m, knee 70, hip 60-65, trunk 30 (Section 6) |
| `start_walk` / `start_run` (0, +/-90, 180 deg) | 0 -> 1.5 / 0 -> 4.0 | -- | 0.6 / 1.1 | -- | Forward lean builds to atan(a/g) (Section 5.1); distance curve |
| `stop_walk` / `stop_run` (L/R foot) | 1.5 -> 0 / 4.0 -> 0 | -- | 0.6 / 0.75 | -- | Smaller push-off one step early, then braking with backward lean, then settle 0.2 s (Section 5.2); distance curve |
| `pivot_run_180` (L/R) | 4.0 -> 0 -> 4.0 | -- | about 0.8 | -- | Spin turn on the braking foot (Section 5.3) |
| `turn_in_place_90/180` (L/R) | 0 | -- | 0.7 / 1.2 | -- | Head, then trunk, then pelvis (Sections 5.3, 9) |
| `jump_start` / `apex` / `fall` / `land_light` / `land_medium` / `land_heavy` | -- | -- | 0.12 / loop / loop / 0.15 / 0.3 / 0.7 | -- | Section 7 tiers |

### 12.2 Blend thresholds (1D speed, phase-synced on foot contacts)

| Speed range (m/s) | Behaviour | Basis |
|---|---|---|
| 0-0.54 | `idle` -> `walk_slow` | -- |
| 0.54-1.5 | `walk_slow` <-> `walk` | Same gait, Model A curve |
| 1.5-2.1 | `walk`: rate up to x1.25 (1.875 m/s, cadence 154, still a plausible fast walk), then stride warp x1.12 to 2.1 | Section 11 |
| **2.1-2.3** | **Crossfade** `walk` -> `jog` over 0.25 s, phase-synced. Hysteresis: run -> walk at 2.0 [T] | Fr 0.5 = 2.20 m/s (Section 2.2) |
| 2.3-4.0 | `jog` <-> `run` | Stride grows faster than cadence [8] |
| 4.0-7.5 | `run` <-> `sprint` | Add an optional `run_fast` at 6.0 m/s (3.75 m, 0.625 s, 192 steps/min) if the midpoint looks mushy |

Everywhere: play rate clamped to [0.85, 1.15] for run and sprint and [0.75, 1.25] for walks. Stride warping covers the rest, up to x1.25 [43].

### 12.3 Procedural layers (in order)

1. **Foot locking** from per-clip contact curves (Section 11).
2. **Two-bone IK plus foot-normal alignment** (+/-25 deg), and **pelvis lowering** (smoothed 0.1 s) on slopes and steps (Sections 8, 11).
3. **Slope posture:** trunk pitch 0.5-1.0 x slope uphill; +10-15 deg knee flexion downhill (Section 8).
4. **Lean:** pitch = 0.7 atan(a_long / g), roll = 0.7 atan(a_lat / g), clamped at 15 deg pitch and 20 deg roll (Section 5).
5. **Head stabilisation:** counter-pitch with a 1 m fixation point; look-ahead two steps on rough ground (Section 9).
6. **Arm-swing additive**, contralateral, with amplitudes from Section 4, while arms stay in their relaxed pose.
7. **Secondary motion** for loose parts only (3-6 Hz, damping ratio 0.3-0.5) (Section 10).

### 12.4 Controller tuning (starting values)

| Parameter | Value | Derivation |
|---|---|---|
| Walk speed | 1.5 m/s | Above the human preferred speed (1.34-1.43 [10]), scaled for leg length |
| Run speed (current "walk") | 4.0 m/s | Unchanged. It is a run (Fr 1.66) |
| Sprint speed | 7.5 m/s (heavy alternative: 6.5) | Fr 5.83 is near a fit human's top speed; 6.5 m/s reads heavier, with Fr 4.4 [9] |
| Acceleration, walk | 2.5 m/s^2 (0 -> 1.5 in 0.6 s, about 1 step) | Brenière & Do: steady after the first step [23]; lean 14 deg |
| Acceleration, run | 3.6 m/s^2 (0 -> 4.0 in 1.1 s, about 3 steps) | Three steps to steady state [24]; lean 20 deg [18] |
| Acceleration, run -> sprint | 2.0 m/s^2 (4.0 -> 7.5 in 1.75 s) | Acceleration falls with speed [19]; lean 11.5 deg |
| Deceleration, walk / run / sprint | 3.0 / 5.5 / 5.0 m/s^2 | Stops in 1-2 / 2-3 steps (Section 5.2); backward lean up to 29 deg is clamped visually to 15 |
| Max lateral acceleration (velocity turning) | 6 m/s^2 | Yaw rate = a / v: **229 deg/s walk, 86 deg/s run, 46 deg/s sprint**. Bank = atan(0.61) = 31 deg physical, shown at 0.7x (clamped at 20) (Section 5.3) |
| Sharp turn (> 90 deg input change at speed > 2.5 m/s) | Trigger a pivot (spin or step turn), dropping speed to about 1.5 m/s | Hase & Stein strategies [26] |
| Turn in place | 90 deg in 0.7 s, 180 deg in 1.2 s | Section 5.3 |
| Jump apex | 0.45 m: v0 = 2.97 m/s, 0.30 s up, 0.61 s airtime | Human CMJ about 0.34 m [30]; heavy cap (Section 10) |
| Jump anticipation | 0.12 s (game compromise; human CMJ takes 0.55-0.9 s) | Sections 7.1, 7.2 [30][32] |
| Landing tiers | < 3.0 / 3.0-4.5 / 4.5-7.0 / > 7.0 m/s impact speed | Section 7.2 [33][34] |
| Crouch speed | 1.1 m/s | Section 6 |
| Stairs | 0.7 x current speed; IK on, forefoot contact | Section 8 [36][37] |
| Camera bob | 20-30 % of pelvis vertical, no pitch bob | Section 9 |

**Open choice for design:**

- 7.5 m/s sprint (heroic, about a fit human's maximum) versus 6.5 m/s (heavy).
- The 4.0 m/s default run is fine physically, but it needs the new 2.8 m stride clip. It must never use the walk clip.

---

## References

1. Perry J, Burnfield JM (2010). *Gait Analysis: Normal and Pathological Function*, 2nd ed. SLACK Inc.
2. Alexander RMcN (1984). The gaits of bipedal and quadrupedal animals. *Int J Robotics Research* 3(2):49-59. https://journals.sagepub.com/doi/10.1177/027836498400300205 ; Alexander RMcN, Jayes AS (1983). A dynamic similarity hypothesis for the gaits of quadrupedal mammals. *J Zool* 201:135-152. https://doi.org/10.1111/j.1469-7998.1983.tb04266.x
3. Kram R, Domingo A, Ferris DP (1997). Effect of reduced gravity on the preferred walk-run transition speed. *J Exp Biol* 200:821-826. https://doi.org/10.1242/jeb.200.4.821
4. Hreljac A (1993). Preferred and energetically optimal gait transition speeds in human locomotion. *Med Sci Sports Exerc* 25(10):1158-1162. https://doi.org/10.1249/00005768-199310000-00012
5. Novacheck TF (1998). The biomechanics of running. *Gait Posture* 7:77-95. https://doi.org/10.1016/S0966-6362(97)00038-6
6. Alexander RMcN (1976). Estimates of speeds of dinosaurs. *Nature* 261:129-130. https://doi.org/10.1038/261129a0
7. Kuo AD (2001). A simple model of bipedal walking predicts the preferred speed-step length relationship. *J Biomech Eng* 123(3):264-269. https://doi.org/10.1115/1.1372322 (step length proportional to v^0.42 from Grieve DW, 1968, as modelled there); Grieve DW, Gear RJ (1966). The relationships between length of stride, step frequency, time of swing and speed of walking for children and adults. *Ergonomics* 9(5):379-399. https://doi.org/10.1080/00140136608964399
8. Cavanagh PR, Kram R (1989). Stride length in distance running: velocity, body dimensions, and added mass effects. *Med Sci Sports Exerc* 21(4):467-479. https://pubmed.ncbi.nlm.nih.gov/2674599/
9. Weyand PG, Sternlight DB, Bellizzi MJ, Wright S (2000). Faster top running speeds are achieved with greater ground forces not more rapid leg movements. *J Appl Physiol* 89:1991-1999. https://doi.org/10.1152/jappl.2000.89.5.1991
10. Bohannon RW, Andrews AW (2011). Normal walking speed: a descriptive meta-analysis. *Physiotherapy* 97(3):182-189. https://doi.org/10.1016/j.physio.2010.12.004
11. Dorn TW, Schache AG, Pandy MG (2012). Muscular strategy shift in human running: dependence of running speed on hip and ankle muscle performance. *J Exp Biol* 215:1944-1956. https://doi.org/10.1242/jeb.064527
12. Hof AL (1996). Scaling gait data to body size. *Gait Posture* 4:222-223. See also Donelan JM, Kram R (2000). Exploring dynamic similarity in human running using simulated reduced gravity. *J Exp Biol* 203:2405-2415. https://www.sfu.ca/locomotionlab/assets/dynsimrun2000.pdf ; Saibene F, Minetti AE (2003). Biomechanical and physiological aspects of legged locomotion in humans. *Eur J Appl Physiol* 88:297-316.
13. Winter DA (2009). *Biomechanics and Motor Control of Human Movement*, 4th ed. Wiley (segment proportions, Fig. 4.1; normative gait curves).
14. Lehman G (2011). Running biomechanics: range of motion with running and increasing speed (summary of Novacheck and the UVA lab, Dicharry). https://www.greglehman.ca/blog/2011/04/07/range-of-motion-during-running ; Dicharry J (2010). Kinematics and kinetics of gait: from lab to clinic. *Clin Sports Med* 29(3):347-364. https://pubmed.ncbi.nlm.nih.gov/20610026/
15. Lee CR, Farley CT (1998). Determinants of the center of mass trajectory in human walking and running. *J Exp Biol* 201:2935-2944. https://doi.org/10.1242/jeb.201.21.2935
16. Orendurff MS et al. (2004). The effect of walking speed on center of mass displacement. *J Rehabil Res Dev* 41(6A):829-834. https://doi.org/10.1682/JRRD.2003.10.0150
17. Hinrichs RN, Cavanagh PR, Williams KR (1987). Upper extremity function in running. I: Center of mass and propulsion considerations; Hinrichs RN (1987) II: Angular momentum considerations. *Int J Sport Biomech* 3:222-241, 242-263. https://journals.humankinetics.com/view/journals/jab/3/3/article-p222.xml
18. Kugler F, Janshen L (2010). Body position determines propulsive forces in accelerated running. *J Biomech* 43(2):343-348. https://doi.org/10.1016/j.jbiomech.2009.07.041
19. Nagahara R, Matsubayashi T, Matsuo A, Zushi K (2014). Kinematics of transition during human accelerated sprinting. *Biol Open* 3(8):689-699. https://pmc.ncbi.nlm.nih.gov/articles/PMC4133722/
20. Murray MP, Sepic SB, Barnard EJ (1967). Patterns of sagittal rotation of the upper limbs in walking. *Phys Ther* 47(4):272-284. https://doi.org/10.1093/ptj/47.4.272
21. Collins SH, Adamczyk PG, Kuo AD (2009). Dynamic arm swinging in human walking. *Proc R Soc B* 276:3679-3688. https://pmc.ncbi.nlm.nih.gov/articles/PMC2817299/
22. Meyns P, Bruijn SM, Duysens J (2013). The how and why of arm swing during human walking. *Gait Posture* 38(4):555-562. https://doi.org/10.1016/j.gaitpost.2013.02.006
23. Brenière Y, Do MC (1986). When and how does steady state gait movement induced from upright posture begin? *J Biomech* 19:1035-1040. https://doi.org/10.1016/0021-9290(86)90120-X ; Brenière Y, Bril B, Fontaine R (1989). *J Mot Behav* 21:20-37 (adult vs child contrast). https://doi.org/10.1080/00222895.1989.10735462
24. Miller CA, Verstraete MC (1996). Determination of the step duration of gait initiation using a mechanical energy analysis. *J Biomech* 29(9):1195-1199. https://pubmed.ncbi.nlm.nih.gov/8872277/
25. Jaeger RJ, Vanitchatchavan P (1992). Ground reaction forces during termination of human gait. *J Biomech* 25(10):1233-1236. https://doi.org/10.1016/0021-9290(92)90080-K
26. Hase K, Stein RB (1999). Turning strategies during human walking. *J Neurophysiol* 81(6):2914-2922. https://doi.org/10.1152/jn.1999.81.6.2914
27. Chang YH, Kram R (2007). Limitations to maximum running speed on flat curves. *J Exp Biol* 210:971-982. https://doi.org/10.1242/jeb.02728
28. Grasso R, Zago M, Lacquaniti F (2000). Interactions between posture and locomotion: motor patterns in humans walking with bent posture versus erect posture. *J Neurophysiol* 83(1):288-300. https://doi.org/10.1152/jn.2000.83.1.288
29. Carey TS, Crompton RH (2005). The metabolic costs of "bent-hip, bent-knee" walking in humans. *J Hum Evol* 48(1):25-44. https://doi.org/10.1016/j.jhevol.2004.10.001
30. McMahon JJ, Suchomel TJ, Lake JP, Comfort P (2018). Understanding the key phases of the countermovement jump force-time curve. *Strength Cond J* 40(4):96-106. https://doi.org/10.1519/SSC.0000000000000375 (accepted manuscript: https://eprints.chi.ac.uk/id/eprint/3266/)
31. Bobbert MF, Gerritsen KGM, Litjens MCA, van Soest AJ (1996). Why is countermovement jump height greater than squat jump height? *Med Sci Sports Exerc* 28(11):1402-1412. https://doi.org/10.1097/00005768-199611000-00009
32. Cooper J (2014). Animating the 3rd Assassin (anticipation / action / follow-through and responsiveness). https://www.gameanim.com/2014/02/11/animating-3rd-assassin/3/ ; Cooper J (2021). *Game Anim: Video Game Animation Explained*, 2nd ed. CRC Press.
33. DeVita P, Skelly WA (1992). Effect of landing stiffness on joint kinetics and energetics in the lower extremity. *Med Sci Sports Exerc* 24(1):108-115. https://doi.org/10.1249/00005768-199201000-00018
34. Zhang SN, Bates BT, Dufek JS (2000). Contributions of lower extremity joints to energy dissipation during landings. *Med Sci Sports Exerc* 32(4):812-819. https://doi.org/10.1097/00005768-200004000-00014 ; [34b] Zhang S, Dufek JS, Bates BT (1996). Mechanical demands on the knee joint during landing activity (abstract). *Med Sci Sports Exerc* 28(5 Suppl). https://doi.org/10.1097/00005768-199605001-00727
35. Lay AN, Hass CJ, Gregor RJ (2006). The effects of sloped surfaces on locomotion: a kinematic and kinetic analysis. *J Biomech* 39(9):1621-1628. https://doi.org/10.1016/j.jbiomech.2005.05.005
36. Riener R, Rabuffetti M, Frigo C (2002). Stair ascent and descent at different inclinations. *Gait Posture* 15(1):32-44. https://doi.org/10.1016/S0966-6362(01)00162-X
37. Protopapadaki A et al. (2007). Hip, knee, ankle kinematics and kinetics during stair ascent and descent in healthy young individuals. *Clin Biomech* 22(2):203-210. https://doi.org/10.1016/j.clinbiomech.2006.09.010
38. Matthis JS, Yates JL, Hayhoe MM (2018). Gaze and the control of foot placement when walking in natural terrain. *Curr Biol* 28(8):1224-1233.
39. Pozzo T, Berthoz A, Lefort L (1990). Head stabilization during various locomotor tasks in humans. I. Normal subjects. *Exp Brain Res* 82(1):97-106. https://doi.org/10.1007/BF00230842
40. Hirasaki E, Moore ST, Raphan T, Cohen B (1999). Effects of walking velocity on vertical head and body movements during locomotion. *Exp Brain Res* 127:117-130. https://doi.org/10.1007/s002210050781
41. Failes I (2013). Monster mayhem: Pacific Rim (Knoll and Hickel on scale and speed). fxguide. https://www.fxguide.com/fxfeatured/monster-mayhem-pacific-rim/
42. McMahon TA, Valiant G, Frederick EC (1987). Groucho running. *J Appl Physiol* 62(6):2326-2337.
43. Epic Games. Pose Warping in Unreal Engine (Orientation, Stride, Slope warping). https://dev.epicgames.com/documentation/unreal-engine/pose-warping-in-unreal-engine ; AnimDistanceMatchingLibrary (play_rate_clamp default [0.75, 1.25]). https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/AnimDistanceMatchingLibrary?application_version=5.7
44. Delayen L (2016). Bringing a Hero from Paragon to Life with UE4 (distance matching). nucl.ai 2016. https://www.gameanim.com/2016/11/23/bringing-hero-paragon-life-ue4/
45. Johansen RS (2009). *Automated Semi-Procedural Animation for Character Locomotion*. MSc thesis, Aarhus University. https://runevision.com/thesis/rune_skovbo_johansen_thesis.pdf
46. Clavet S (2016). Motion Matching and the Road to Next-Gen Animation. GDC 2016. https://ubm-twvideo01.s3.amazonaws.com/o1/vault/gdc2016/Presentations/Clavet_Simon_MotionMatching.pdf
47. Zadziuk K (2016). Motion Matching, The Future of Games Animation... Today. GDC 2016 (Ubisoft Toronto).
48. Holden D, Kanoun O, Perepichka M, Popa T (2020). Learned Motion Matching. *ACM Trans Graph* 39(4).
49. Rosen D (2014). Animation Bootcamp: An Indie Approach to Procedural Animation. GDC 2014. https://www.wolfire.com/blog/2014/05/GDC-2014-Procedural-Animation-Video/
50. Williams R (2001). *The Animator's Survival Kit*. Faber & Faber (walk timing conventions, e.g. a natural walk "on 12s" = 2 steps/s at 24 fps; used only as a cross-check of the 120-steps/min walking cadence).
