# 02 - Human vision and perception for the game camera, comfort and rendering

Research brief for the third-person camera (`Design/GAME-Camera.md`, `assets/config/camera.ron`), the render
presets, the sky/exposure/fog setup (`assets/config/sky.ron`), terrain LOD (`assets/config/terrain.ron`) and the
Sentinel's procedural head look-at. Numbers first; every number has a source in the reference list at the end
(`[n]`). "Rule of thumb" marks values that come from practice or from my own derivation, not from a measured
study. "Derived" marks arithmetic done here from cited inputs.

Conventions used below: camera.ron FOVs are **vertical** (GAME-Camera.md: "60° vertical default, about 90°
horizontal at 16:9"). Horizontal FOV = `2·atan(aspect · tan(vFOV/2))`. Visual angles on the player's retina
are written "visual °", angles inside the game camera "game °".

---

## 1. Visual field, acuity and the choice of FOV

### 1.1 The human visual field

| Quantity | Value | Source |
|---|---|---|
| Horizontal field, both eyes, eyes still | slightly over 210° | Traquair 1938, Strasburger 2020, via [1] |
| Vertical field | ~130-150° (about 60° up, 70-75° down) | Traquair 1938 via [1] |
| Binocular overlap (stereo) | ~114° horizontal | Howard & Rogers 1995 via [1] |
| Monocular crescents | ~50° each side | Strasburger & Jüttner 2024 via [1] |
| Fovea | ~5° across; ~0.03 % of the surroundings seen at high acuity at once | Freedman 2008 [4] |
| Foveal acuity | ~1 arcmin (20/20); CSF cut-off ~50-60 cycles/° | Campbell & Robson 1968 [56] |
| Peak contrast sensitivity | ~3-5 cycles/°; threshold ~0.5-1 % contrast at the peak | Campbell & Robson 1968 [56] |
| Acuity vs eccentricity E | MAR(E) ≈ MAR₀·(1 + E/E₂), E₂ ≈ 1-3° → at 10° acuity is ~1/5-1/10 of foveal | Strasburger et al. 2011 [3] |
| Oculomotor range | ±40-45° horizontal (smaller vertically) | Freedman 2008 [4] |
| Peripheral motion sensitivity | motion is detected far into the periphery even where form acuity is poor | McKee & Nakayama 1984 [59]; Strasburger 2011 [3] |

### 1.2 What a screen actually covers (derived)

Geometric FOV = the angle the screen subtends at the player's eye.

| Setup | Screen W × H | Distance | Geometric hFOV / vFOV | Pixel size (visual) |
|---|---|---|---|---|
| 24" 16:9, 1080p | 53 × 30 cm | 60 cm | 48° / 28° | 1.6 arcmin |
| 27" 16:9, 1440p | 60 × 34 cm | 65 cm | 49° / 29° | 1.2 arcmin |
| 34" 21:9, 3440×1440 | 80 × 33 cm | 70 cm | 59° / 27° | 1.1 arcmin |
| 55" TV, 4K | 122 × 69 cm | 2.5 m | 27° / 16° | 0.4 arcmin |
| 7" handheld (Deck-class) | 15 × 9.4 cm | 35 cm | 24° / 15° | ~1.6 arcmin |

Two conclusions: (a) the screen fills only the central ~25-60° of a ~210° field, so the far periphery (where
vection is driven most strongly [21]) sees the room, not the game; (b) on desktop monitors one pixel is about
the foveal acuity limit (~1 arcmin), which matters for LOD thresholds (section 6).

### 1.3 Game FOV vs geometric FOV

Matching game FOV to geometric FOV (scale factor 1.0) feels like a narrow "tunnel" on a monitor (~29° vertical).
Every game minifies: with vFOV 60° on a 27" monitor the scale factor is `tan(14.5°)/tan(30°) = 0.45` (derived);
on a TV 0.24. In head-coupled VR, both minification (0.5) and magnification (2.0) raised simulator sickness
significantly over 1.0 [19]; that study is head-coupled so it does not transfer directly to a desk, but it
explains why players on PCs (close, large screens) complain about narrow FOVs and players on TVs about wide
ones [54a]. Wider display FOV raises presence **and** sickness, saturating above ~140° [20]. There is no single
correct default; it must be adjustable [54a][55].

Vertical → horizontal conversion (Hor+, the vertical is fixed; derived):

| vFOV (game °) | hFOV 16:9 | hFOV 21:9 (3440×1440) | Edge stretch 16:9 (1/cos² at the side edge) |
|---|---|---|---|
| 45 | 73° | 89° | 1.42× |
| 48 (current aim) | 77° | 93° | 1.53× |
| 50 (current min) | 79° | 96° | 1.60× |
| 55 | 86° | 102° | 1.83× |
| 60 (current default) | 92° | 108° | 2.05× |
| 64 (default + sprint kick) | 96° | 113° | 2.24× |
| 75 (current max) | 108° | 123° | 2.85× |
| 80 | 112° | 127° | 3.2× |

Rectilinear projection magnifies radially by 1/cos²θ at angle θ off-axis; above ~100-110° horizontal the edges
look stretched ("fishbowl", the term Halo Infinite uses in its FOV help text [55]). Common comfortable range in
shipped games is ~60-110° horizontal (rule of thumb; Minecraft goes to 110° [55]).

**Framing check (derived).** With the 0.45 m shoulder offset at 3.5 m and vFOV 60°, the Sentinel's centre sits at
~44 % of screen width (6 % off centre); at 1.8 m at ~38 %; in aim (0.55 m at 1.4 m, vFOV 48°) at ~25 %, i.e. on
the left third line. That is a good progression: near-centre while exploring (centre bias, section 7), thirds
when aiming so the crosshair and the target area are clear.

### 1.4 Recommendations

| Parameter | Current | Recommended | Why |
|---|---|---|---|
| Default vFOV (orbit) | 60° | **60° PC, 55° console/TV profile** | 92° h on 16:9; TV minification is twice as strong |
| Player range | 50-75° | **45-80°**, cap horizontal at ~120° (switch to Vert- beyond 21:9) | TV players need narrower, close-monitor players wider [54a][55]; edge stretch > 3× above 80° |
| Aim FOV | 48° absolute | **player FOV × 0.8** (= 48° at 60°) | an absolute 48° becomes a 1.68× zoom jump when the player chose 75° |
| Sprint kick | +4°, half-life 0.25 s | **+3 to +5° (≤ 8 % of base)**, rise half-life 0.25-0.35 s, fall 0.4-0.5 s, off with reduce motion / FOV effects | radial flow change mimics acceleration; keep it small and slow to return (section 3) |
| Ultrawide | not specified | Hor+ to 21:9, then lock hFOV ≈ 120° | avoid > 3× edge stretch |

---

## 2. Eye and head movement

| Quantity | Value | Source |
|---|---|---|
| Saccade latency | ~200 ms (150-250) | Purves et al. 2001 [5] |
| Saccade duration | ~15-100 ms; 1.5-3 ms per degree in humans | [5]; Freedman 2008 [4] |
| Saccade peak velocity | rises with amplitude, saturating at several hundred °/s (~900-1000°/s in monkeys) | Bahill et al. 1975 [58]; [4] |
| Saccade rate | 3-4 per second | [4] |
| Smooth pursuit latency | ~100-130 ms | Lisberger et al. 1987 [57] |
| Smooth pursuit gain | ≈ 0.9 up to ~100°/s target speed (predictable ramps), saturating above with large variance; one subject in five reached only 60 % | Meyer, Lasker & Robinson 1985 [6] |
| VOR latency | 8.6 ms mean (head-impulse) | Collewijn & Smeets 2000 [7] |
| VOR gain | ≈ 1.0-1.1 (head-impulse testing, 1.08 ± 0.10 in 22 subjects) | [7]; Hirvonen et al. 2007, JAMA Otolaryngol (rule-of-thumb range) |
| Head pitch while walking | head stabilised near earth-horizontal; < 20° even when hopping; angular velocity < 140°/s | Pozzo, Berthoz & Lefort 1990 [8] |
| Vertical head translation | 1-25 cm across walking...hopping (walking at the low end, a few cm) | [8] |
| Head bob frequency | 1.4 Hz at 0.6 m/s to 2.5 Hz at 2.2 m/s; ~2.0 Hz over 0.8-1.8 m/s | Hirasaki et al. 1999 [9] |
| Head pitch strategy | at > 1.2 m/s head pitch compensates vertical translation so the head points at a fixed point ahead | [9] |

### 2.1 Implications for a third-person camera

1. **No head bob.** In real walking the head moves a few cm at ~2 Hz, but the VOR (8.6 ms, gain ~1) and head
   pitch compensation keep the world stable on the retina [7][8][9]. A seated player gets no vestibular signal,
   so any bob shown on screen is real retinal slip that the real world never produces. GAME-Camera.md already
   says "no head-bob"; keep it, and also make sure the **pivot does not inherit the Sentinel's gait bob**.
   Derived: the current `position_half_life_s: 0.08` is a first-order low-pass with cutoff ≈ 1.4 Hz, which
   only attenuates a 2 Hz bob by ~43 %. Use a separate vertical half-life of **0.18-0.25 s** (cutoff ≈ 0.5-0.6
   Hz, ~70-75 % attenuation at 2 Hz) or drive the pivot from the smoothed root, not a body bone.
2. **Camera rates and pursuit.** A game yaw rate maps to a smaller visual rate because the screen is minified:
   at vFOV 60° on a 27" monitor, 60 game °/s sweeps the screen centre at ~32 visual °/s (derived, ratio 49°/92°).
   That is inside accurate pursuit (gain ~0.9) [6]. So **automatic** rotations up to ~60 game °/s are trackable;
   above ~100 visual °/s pursuit fails and the scene smears (player-driven mouse turns are exempt, see 3.1).
3. **Spring times.** Pursuit needs ~100-130 ms to start [57]; a camera that starts moving abruptly without input
   is "missed" for that time and feels like a jolt. Automatic motions should ease in over ≥ 0.3 s (rule of
   thumb grounded in [57]). Player-driven rotation should be as direct as possible: local input latency as low
   as 41 ms measurably degraded aiming [23]. The current `rotation_half_life_s: 0.04` adds an exponential lag
   with time constant 58 ms (derived) to mouse look - **flag**: use 0 for mouse, keep 0.02-0.04 s only for
   gamepad sticks (GAG lists "mouse smoothing" among sickness triggers [54b]).

---

## 3. Motion sickness and comfort

### 3.1 Mechanisms and measured effects

| Factor | Evidence | Source |
|---|---|---|
| Sensory conflict | visual self-motion without matching vestibular input causes sickness | Reason & Brand 1975 [15]; GAG [54c] |
| Vection | large-field rotation induces illusory self-rotation, mainly from the periphery | Brandt, Dichgans & Koenig 1973 [21] |
| Oscillation frequency | physical motion sickness peaks ~0.2 Hz; visually induced (fore-aft) sickness peaked at **0.2-0.4 Hz**, lower at 0.025 Hz and 1.6 Hz | Diels & Howarth 2013 [18]; Diels 2008 thesis via [18] (angular stimulation studies found ~0.06 Hz) |
| FOV | SSQ and presence rise with display FOV, asymptote beyond 140° | Lin et al. 2002 [20] |
| Image scale | 0.5× and 2× scale both worse than 1× (HMD) | Draper et al. 2001 [19] |
| Latency | added 125-250 ms did not raise sickness in [19]; it does hurt aiming from 41 ms [23]; VR guidance < 20 ms | [19][23][54c] |
| Control | the person in control (driver) is rarely sick; passengers are | Rolnick & Lubow 1991 [22] |
| Measurement | Simulator Sickness Questionnaire (nausea, oculomotor, disorientation) | Kennedy et al. 1993 [16]; cybersickness profile is disorientation-dominant [17] |

Game-specific triggers listed by accessibility guidelines: head/weapon bob, motion blur, chromatic aberration,
mouse smoothing, camera shake and tilting, changing where the character looks without player input, narrow or
wide FOV, auto-centering [54a][54b][55]. XAG 117 asks for: adjustable FOV, sensitivity, toggles or 0-100 %
sliders for shake / blur / full-screen effects, and the ability to disable automatic camera movement (Sea of
Thieves: auto-centre toggle + delay + speed sliders) [55]. Nesky's GDC 2014 list adds the camera-specific ones:
velocity-based tracking instead of snapping, careful collision, preserving the mental map across cuts, and
letting players turn motion effects off [48].

Two consequences: (1) **player-driven rotation is tolerated far better than automatic rotation** [22]; the
budget below is for motion the player did not command. (2) **Sustained oscillation in 0.1-0.5 Hz is the worst
band** [18]; one-off transients and high-frequency jitter are less nauseogenic.

### 3.2 Comfort spec for this game

| Effect | Default | Hard cap | Reduce motion | Source / reasoning |
|---|---|---|---|---|
| Auto-recenter speed | 45-60 game °/s | 60 °/s | 30 °/s, or off via toggle | 2.1 (pursuit), [55] |
| Auto-recenter acceleration | ease in over 0.4 s (≤ 150 °/s²), ease out by spring | 200 °/s² | 75 °/s² | pursuit latency [57]; rule of thumb |
| Auto-recenter delay | 2.5 s | ≥ 1.5 s | 4 s | rule of thumb; expose slider [55] |
| Automatic pitch changes | none in orbit (yaw only) | - | - | Nesky [48]; Haigh-Hutchinson [49] (rule of thumb) |
| Roll | 0 (only shake, ≤ 0.5°) | 1° | 0 | GAG "tilting" [54b] |
| Shake rotation (impulse) | landing 0.5-1°, heavy impact 2-2.5° | 2.5° | 0 (or 0-100 % slider) | Eiserloh: rotational shake reads well in 3D [51] |
| Shake translation | 0-1 cm | 2 cm | 0 | Eiserloh: translational shake is "VERY BAD" in 3D [51] |
| Shake duration | trauma decays in ≤ 0.6-1 s; shake = trauma² | sustained shake ≤ 0.5° | none | [51] |
| Shake noise frequency | 10-18 Hz smoothed noise (Perlin), not white noise | - | - | [51]; keep far above 0.1-0.5 Hz band [18] |
| Ambient sway (wind) | off by default, or ≤ 0.15°, aperiodic | 0.3° | 0 | sits in the 0.2-0.4 Hz VIMS band [18] |
| FOV kick | +4° (≤ 8 %) | +6° | 0 | 1.4 |
| Collision pull-in | as fast as needed (0.03 s ok) | - | - | clipping is worse than a quick dolly |
| Collision ease-out | 0.35-0.5 s | - | 0.5 s | avoid pumping; Nesky [48] |
| Frame pacing | locked 60+ fps, no hitches during pans | - | - | GAG: constant frame rate [54c] (rule of thumb outside VR) |

"Reduce motion" (single switch in Comfort, `AccessibilitySettings`) should set: shake 0 %, translation shake 0,
FOV kick off, wind sway off, motion blur off, chromatic aberration / lens effects off, auto-recenter at 50 %
speed (separate toggle to disable), traversal auto-swing off (already in the design), look-ahead and framing
bias halved, all blend/cut transitions ≥ 0.35 s with fades instead of fast whips, UI animations off, lightning
flashes softened (section 7). Separate sliders (0-100 %) for shake, blur and full-screen effects as in XAG 117
[55]. Playtest with the SSQ [16]; Stanney et al. 1997 as commonly cited treat total scores < 5 as negligible,
5-10 minimal, 10-15 significant, > 20 a problem [17] - aim for "minimal" after 30 min of traversal.

---

## 4. Exposure and eye adaptation

### 4.1 Real luminance and adaptation

| Scene | Luminance (cd/m²) | Source |
|---|---|---|
| Solar disk at noon | 1.6 × 10⁹ | [26] |
| Sunlit snow (albedo 0.8-0.9, 100 klx) | ~2.5-2.9 × 10⁴ | derived, L = E·ρ/π |
| Clear sky (noon / average) | 10 000 / 8 000 (3 000-5 000 elsewhere) | [26] |
| Sunlit grass/rock (albedo 0.2, 100 klx) | ~6 400 | derived |
| Moon surface | 2 500 | [26] |
| Cloudy sky at noon / average | 1 000 / 2 000 | [26] |
| Mesopic/photopic boundary | ~5 | CIE 191:2010 [25]; [26] |
| Moonlit ground (0.05-0.32 lx) | ~10⁻³-2·10⁻² ("photographic scene lit by full moon" 1.4 × 10⁻³) | [26]; derived |
| Scotopic/mesopic boundary | ~0.005 | [25][26] |
| Absolute threshold | ~10⁻⁶ (10⁻⁵ after 40 min dark) | [26]; [24] |

| Photographic EV100 (K = 12.5, L = 2^(EV−3)) | EV100 | Source |
|---|---|---|
| Snow/sand, full sun | 16 | [27] |
| Typical scene, full sun ("sunny 16", 4 096 cd/m²) | 15 | [27] |
| Hazy sun / cloudy bright / heavy overcast | 14 / 13 / 12 | [27] |
| Sunset | 12-14 before, 9-11 after | [27] |
| Landscape in full moonlight | −3 to −2 | [27] |
| Quarter moonlight | −6 | [27] |

Adaptation dynamics [24]: dark adaptation is two-phase - cones recover first and plateau after ~5-10 min
(rod-cone break at ~5-8 min), rods continue and reach absolute threshold after ~30-40 min. Light adaptation is
much faster (seconds for most of it). Vision is photopic above ~5 cd/m², mesopic 0.005-5, scotopic below 0.005;
peak sensitivity moves from 555 nm to 507 nm (Purkinje shift), colour fades as rods take over [25][24].
Moonlight is physically slightly redder than sunlight, but it is **perceived** bluish and desaturated; night
renderers reproduce this with a scotopic blue shift and loss of acuity [32][33]. Weber's law (ΔL/L roughly
constant, ~1-2 % in photopic vision) is why exposure is controlled in log units (EV) and why EV/s speeds feel
uniform (rule of thumb from [56] and the 2 % Koschmieder threshold in [28]).

### 4.2 How games fake it

- **Metering**: luminance histogram, ignore the darkest and brightest tails. Bevy 0.20 `AutoExposure` defaults:
  histogram range −8..8 EV, filter 0.10..0.90, `speed_brighten` 3 EV/s (dark → bright), `speed_darken` 1 EV/s
  (bright → dark), linear-to-exponential transition at 1.5 EV, optional metering mask and compensation curve
  [29]. Unreal: Low/High percent "good values" 70-80 / 80-95, Speed Up/Down in f-stops/s, exposure-bias curve
  driven by scene EV100 [30]. The asymmetric speeds copy the human asymmetry (light adaptation fast, dark slow)
  compressed from minutes to seconds.
- **Physical camera**: Bevy `Exposure::exposure() = 2^−EV100 / 1.2`; its presets are `SUNLIGHT` 15, `OVERCAST`
  12, `INDOOR` 7 [29]; Frostbite uses the same EV100 model [31].

### 4.3 Checking the current sky values (derived)

- **Day EV100 13.5** with ~100 klx: sunlit albedo-0.2 ground → 6 400 cd/m² × 2^−13.5/1.2 ≈ **0.46** pre-tonemap
  (middle grey is 0.18); fresh snow ≈ 1.8; average sky ≈ 0.58. At EV100 15 (Bevy `SUNLIGHT`, sunny-16 [27][29])
  the same ground lands at 0.16 ≈ middle grey. **Flag**: 13.5 is ~1.5 EV brighter than photographic metering.
  That may be an art choice, but snow, the caldera's pale rock and cloud tops will compress into the tonemapper
  shoulder. Recommend day **14.5-15**, then brighten through an artistic compensation curve if needed.
- **Night EV100 −1.5** with 0.32 lx full moon: ground ≈ 0.02 cd/m² → ≈ 0.048 pre-tonemap, ~2 EV under middle
  grey; photographic metering would be ≈ −2.6 (and [27] gives −3 to −2). So night renders ~1-1.5 EV darker than
  a camera would - correct for a game: it reads as night, while a fully dark-adapted human would see more but
  without colour. Keep −1.5; add the perceptual night look instead of raising exposure.
- The schedule is driven by sun elevation (8° → −14°, i.e. through civil and nautical twilight) - reasonable.

### 4.4 Recommended exposure model

1. **Hybrid**: keep the scheduled EV100 (sun elevation) as the base; add Bevy `AutoExposure` as a **clamped
   offset of ±2 EV** around it for local changes (forest canopy, caves, the lab interior). Night must never
   auto-adapt to day brightness (human scotopic vision would, but the game needs night to read as night).
2. Speeds: **dark → bright 2.5-3 EV/s, bright → dark 0.8-1 EV/s**, exponential tail from 1.5 EV (Bevy
   defaults [29]). A cave 6-7 EV darker than daylight then takes ~6-8 s to open up, the exit ~2-3 s: minutes of
   real dark adaptation compressed to a playable time (rule of thumb from [24]).
3. Metering: filter 0.10-0.90 (or 0.6-0.9 for outdoor scenes dominated by sky, cf. Unreal's 70-95 % [30]);
   centre-weighted mask (weights ~1.0 in the centre, 0.3 at edges, lower weight on the top 25 % where the sky
   sits) so the sky does not darken the ground and the Sentinel.
4. **Night look** when adapted luminance < ~3 cd/m² (mesopic): progressive desaturation (to ~30 % saturation at
   0.005 cd/m²) and a blue shift toward ~507 nm, plus slight blur of fine detail [25][32][33]. The current moon
   colour (0.75, 0.82, 1.0) bakes the blue into the light; prefer a perceptual post step so lamps and emissives
   at night keep their real hue.
5. Exposure changes during cuts/teleports: snap to the new target (no adaptation animation across a cut).

---

## 5. Depth of field, motion blur, bloom and lens effects

| Eye fact | Value | Source |
|---|---|---|
| Depth of focus of the eye | ≈ ±0.3 dioptres | Campbell 1957 [34] |
| Accommodation latency / response | ~0.3-0.4 s latency, ~0.5-1 s to settle | Campbell & Westheimer 1960 [35] |
| Motion blur during pursuit | the tracked object is stabilised on the retina and seen sharp; only the background slips | [6][57] |
| Glare | intraocular scatter produces a veiling luminance around bright sources ∝ E/θ² (Stiles-Holladay) and a bloom/halo | Spencer et al. 1995 [36] |

**Depth of field.** Focused at the orbit distance (3.5 m = 0.29 D), ±0.3 D puts everything from ~1.7 m to
infinity in focus (derived). In normal play the eye shows **no visible DoF**; a blurred background is a camera
artefact that hides the information an exploration game is about. Use DoF only in `Inspect` (0.7 m = 1.43 D →
sharp from ~0.58 to 0.88 m, derived), `Photo`, `AuthoredShot` and cutscenes; focus pulls ≥ 0.3 s (eye
accommodation timing [35]). Off in gameplay at every preset; toggle in Comfort.

**Motion blur.** Camera-motion blur smears the very background the eye tries to track during a pan, and the
seated player's eye is already blurred by sample-and-hold displays (an object at 1 000 px/s smears ~16 px at 60
Hz, derived). It is a listed sickness trigger [54b][55]. Keep the current `motion_blur: false` on every preset;
if added later, make it per-object only (fast props, VFX), ≤ 180° shutter (half a frame), length cap ~24-32 px
at 1440p, slider 0-100 %.

**Bloom.** Physically justified as veiling glare [36]: subtle, energy-conserving, no threshold (Bevy
`Bloom::NATURAL`-style), strongest around the sun, emissives and the visor. Keep on for Medium+; give it an
intensity slider. Avoid anamorphic streaks and lens dirt in gameplay.

**Chromatic aberration, vignette, film grain, lens flare.** The eye does not show them as camera-style artefacts;
GAG lists chromatic aberration as a trigger [54b]. Off by default; photo mode only.

---

## 6. Distance perception, atmosphere and LOD

### 6.1 Depth cues by distance

Cutting & Vishton 1995 [37] rank cues by space: personal (< 2 m), action (2-30 m) and vista (> 30 m). In vista
space - most of a 1.5 km valley - binocular disparity and motion parallax are weak; what remains is
**occlusion, relative/familiar size, height in the visual field and aerial perspective**. Distance on the ground
is also judged from the angle below the horizon (Ooi et al. 2001 [60]). Practical rules (derived from [37][60]):

- Place objects of known size (trees of consistent species height, pylons, energy sites, 1.857 m Sentinel)
  at several distances; repeat them so relative size reads.
- Keep the horizon visible in most orbit framings (pitch default −11.5° does this) and avoid flat, uniform
  ground textures that remove texture gradients.
- Layer ridges so each one occludes the next and gets progressively lower contrast and bluer.

### 6.2 Aerial perspective numbers

Koschmieder: apparent contrast C(x) = C₀·e^(−σx); visibility V = −ln(Cₜ)/σ, i.e. **V = 3.912/σ for a 2 %
threshold** (lab thresholds 1.8-3 %) [28], **V = 2.996/σ for 5 %** - the threshold Bevy's
`FogFalloff::from_visibility*` uses (`REVISED_KOSCHMIEDER_CONTRAST_THRESHOLD = 0.05`) [29]. Pure Rayleigh air
limits visibility to ~296 km; fog < 1 km, mist 1-2 km, haze 2-5 km [28].

**Flag**: `sky.ron` says "visibility = distance where contrast drops to 1/50", but `sdk/sky/fog.rs` calls
`FogFalloff::from_visibility_colors`, which uses 5 %. The numbers are therefore 5 % visibilities (the
meteorological convention); fix the comment, not the values.

Current presets evaluated (σ from the 5 % threshold; derived):

| Preset | V | σ (1/m) | Contrast left at 100 m | at 500 m | at 1.5 km (valley) | Verdict |
|---|---|---|---|---|---|---|
| clear | 14 000 m | 2.1 × 10⁻⁴ | 98 % | 90 % | 73 % | good: far ridges ~27 % washed out, valley readable; real clear days reach 20-50+ km, but the Bevy atmosphere adds its own Rayleigh/Mie aerial perspective on top |
| haze | 2 600 m | 1.15 × 10⁻³ | 89 % | 56 % | 18 % | matches WMO haze (2-5 km); far end of the valley barely visible |
| fog | 280 m | 1.07 × 10⁻² | 34 % | 0.5 % | 0 | dense fog; fine for mood; interactables at 30-50 m keep 58-72 % contrast |

Recommendations: add a **mist preset at V ≈ 1 200 m** between haze and fog so weather blends do not jump from a
readable valley to 280 m; keep fog ≥ 200 m during traversal-heavy weather and use the 280 m preset for set
pieces (rule of thumb). Keep blue-shifted extinction (as configured) - the colour shift is itself a depth cue
[37]. Do not stack the distance fog's clear preset and the atmosphere's aerial perspective without checking the
combined contrast at 1.5 km (target 60-80 % left on clear days).

### 6.3 When is LOD pop-in noticed?

| Fact | Value | Source |
|---|---|---|
| Foveal acuity | ~1 arcmin ≈ 1 pixel on desktop monitors | [56]; 1.2 |
| Peripheral acuity | falls quickly with eccentricity, but motion and transients are still detected | [3][59] |
| Abrupt onsets capture attention automatically | even when task-irrelevant | Yantis & Jonides 1984 [43] |
| Change blindness | large changes go unnoticed when their transient is masked (blank, cut, saccade, "mudsplash") | Rensink et al. 1997 [38] |
| Supra-threshold LOD | above threshold, detail **contrast** predicts noticeability better than detail size | Watson et al. 2004 [39] |
| Popping predictors | perceptually-based popping prediction uses spatio-velocity vision models | Schwarz & Stamminger 2009 [40] |

The peripheral paradox: the periphery cannot see the detail that changed, but it **does** see the temporal
transient of a pop, which pulls the eye there [43][59]. So pops must be either below the acuity limit (screen-space
error ≤ ~1 px) or masked in time (crossfade/morph, or during a cut/fade [38]).

**Screen-space error rule (derived).** Projected error in pixels ε = δ · K / d with K = H_px / (2·tan(vFOV/2)).
At 1440p and vFOV 60°, K ≈ 1 247 px/rad. For ε ≤ 1 px:

| Switch distance d | max allowed geometric error δ (1 px) | δ at 2 px |
|---|---|---|
| 240 m (LOD0→1 now) | 0.19 m | 0.38 m |
| 480 m (LOD1→2) | 0.38 m | 0.77 m |
| 900 m (LOD2→3) | 0.72 m | 1.44 m |

So the fixed `lod_distances_m (240, 480, 900)` are only right if each chunk's decimation error stays below those
δ. Recommend: have `terrain_bake` write the per-chunk max vertical error of LOD1-3 into `chunk_bounds.ron`, and
derive the switch distance per chunk as d = δ_max · K / ε with **ε = 1 px (High/Ultra), 2 px (Low/Medium)**,
recomputed from the actual resolution and FOV (a 75° FOV halves K and halves the needed distance; a 4K screen
doubles it).

**Transitions.** The project turned the dithered crossfade off because two differently shaded LODs and the 4×4
ordered dither showed as a dotted band (`terrain.ron`). Options, best first: (1) **CDLOD-style vertex morphing**
for terrain over the last 15-25 % of each LOD band (geometry converges, shading converges with it; Strugar 2009
[42]) - no dither needed; (2) a **time-based** dither crossfade of 0.25-0.5 s using blue-noise (not 4×4 ordered)
dither resolved by TAA, for props and foliage; (3) switch hysteresis of 5-10 % of d so a camera hovering at the
boundary never flickers. Prefer swapping during cuts, teleport fades and fast player turns (rule of thumb from
[38]). Foliage: fade density and scale over a band ≥ 20 % of the draw distance and match the terrain albedo to the
grass colour so the carpet does not visibly end (rule of thumb).

---

## 7. Attention and readability

| Fact | Value | Source |
|---|---|---|
| Central fixation bias | viewers fixate the screen centre regardless of image content or task | Tatler 2007 [44] |
| Text contrast (WCAG) | 4.5:1 normal text, 3:1 large text | WCAG 1.4.3 [45] |
| Non-text UI contrast | 3:1 against adjacent colours | WCAG 1.4.11 [45] |
| Flashing | ≤ 3 general/red flashes in any 1 s; flashing area < 25 % of any 10° field (~0.006 sr) | WCAG 2.3.1 [45] |
| Colour-vision deficiency | ~8 % of men, ~0.5 % of women (red-green, Northern European descent) | Birch 2012 [47] |
| CVD-safe palette | Okabe-Ito 8 colours (black, orange, sky blue, bluish green, yellow, blue, vermillion, reddish purple) | Okabe & Ito 2002 [46] |

Rules for this game:

- **Placement.** Keep the Sentinel near the centre while exploring (~44 % width, 1.3) - the player looks there
  anyway [44]. Put prompts and interaction markers near the character / crosshair; reserve screen corners for
  slow-changing status.
- **Interactables.** Encode by luminance contrast + shape + (subtle) motion, never hue alone. Outlines
  (`bevy_mod_outline`) dual-tone (dark outer, light inner) so they keep ≥ 3:1 against both sky and rock [45];
  2-3 px at 1080p. Use Okabe-Ito hues for categories [46]; test with a CVD simulator.
- **Peripheral motion.** Motion and onsets in the periphery grab attention automatically [43][59]: use them for
  things that deserve it (threats, an energy site powering on) and suppress decorative animation elsewhere.
  Attention pulses ≤ 1-2 Hz and never ≥ 3 flashes/s [45].
- **Weather flashes.** Lightning: full-screen luminance flashes are "general flashes" under WCAG 2.3.1 - at most
  3 per second, ideally 1 bright flash then a slower decay; reduce-motion caps flash brightness change at
  < 10 % or replaces it with a gradual sky brighten [45].

---

## 8. The Sentinel's head and visor (procedural look-at)

### 8.1 Human eye-head coordination

| Quantity | Value | Source |
|---|---|---|
| Eye-only range (gaze shifts made without head) | mean 35.8° wide (±18°), SD 31.9° - huge individual variation | Stahl 1999 [10] |
| Head contribution beyond that range | head amplitude ≈ **0.77** × (eye eccentricity the shift would otherwise need) | Stahl 1999 [10] |
| Customary ocular motor range at rest after a shift | ~44° wide (±22°) | Stahl 1999 [10] |
| Eye range limit | ±40-45° | Freedman 2008 [4] |
| Order | eyes lead (saccade ~200 ms after a target appears [5]); head starts at about the same time or later and finishes after the eyes; VOR counter-rotates the eyes as the head arrives | [4][7] |
| Head kinematics | head movements follow a "main sequence": peak velocity and duration grow with amplitude (as saccades, but slower) | Zangemeister et al. 1981 [11] |
| Neck range (young adults) | rotation ±70-71° (SD ~10°), flexion 58°, extension 59°, lateral flexion ±42° | Apti et al. 2023 [12] |
| Head stabilisation while walking | head stays near level, points at a fixed point ahead | [8][9] |
| Blinks | 17/min at rest, 26/min talking, 4.5/min reading; 300-400 ms each | Bentivoglio et al. 1997 [13]; Abelson & Walker 2007 [14] |

### 8.2 Applying it to the Sentinel

The Sentinel has a visor, not visible eyes, so the "eye" layer is the **visor glow** (a light bar or hot-spot
that can slide inside the visor), and the head does what eyes + head do for a human.

| Parameter | Value | Basis |
|---|---|---|
| Visor-only zone | target within ±12° of head forward: move only the visor hot-spot, no head turn | lower end of the eye-only range [10] (robots read better with a deliberate head) |
| Head share beyond | head yaw = 0.8 × (target angle − 12°), the visor covers the rest | slope 0.77 [10] |
| Head yaw limit | ±60° comfortable, ±70° hard | ~85 % of neck rotation [12] |
| Head pitch limit | −40° (down) / +35° (up) comfortable | ~70 % of flexion/extension [12] (rule of thumb) |
| Beyond limits | recruit the upper spine/chest up to ±25° extra; beyond ±85° total drop the target and return to forward (hysteresis: acquire < 80°, release > 90°) | rule of thumb |
| Latency | visor reacts 0.10-0.15 s after a new target, head starts 0.05-0.1 s after the visor | saccade/pursuit latencies [5][57]; eyes-lead order [4] |
| Speed | critically damped spring, half-life 0.08-0.12 s for alert orienting (peak ~150-250 °/s on 60° turns), 0.25-0.4 s for idle glances | head main sequence [11] (values rule of thumb) |
| Walking | hold head pitch on a fixation point 4-8 m ahead; counter-rotate torso pitch/roll so the visor stays level (≤ 2-3° residual) | [8][9] |
| Idle glances | every 3-8 s, dwell 0.5-2 s, amplitude 10-40° | rule of thumb (humans make 3-4 saccades/s [4], head glances are much rarer) |
| "Blink" | optional visor dim of 150-300 ms every 4-10 s (status pulse), never in sync with glances | blink data [13][14], slower for a machine (rule of thumb) |

Target priority (rule of thumb): threat in view > entity interacting with the Sentinel > interactable within 5 m
and ±60° > point of interest (energy site, teleport pad, resource node) within 25 m > camera aim point.
- **Exploring**: look toward the camera's aim direction when the player looks around (the body faces the walk
  direction per mixed facing), clamped to the limits; when the camera aim is behind the head limits, look
  forward. Fade the weight to 0 while sprinting fast turns to avoid the head lagging oddly.
- **Aim mode**: head and visor lock to the aim point (weight 1, half-life 0.06 s) - it doubles as a gameplay cue.
- **Camera in front** (player orbits to the face): look at the camera for ≤ 2-3 s, then glance away; a permanent
  stare reads as uncanny (rule of thumb).
- Never let look-at drive the **camera** (the camera only follows the pivot); this keeps head motion out of the
  player's view stabilisation.

---

## 9. Recommendations for this game (checklist)

Values marked **flag** differ from the current files.

### camera.ron

| Key | Current | Recommended | Section |
|---|---|---|---|
| `fov.default_deg` | 60 | 60 (PC), 55 (TV/console profile) | 1.3 |
| `fov.min_deg / max_deg` | 50 / 75 | **flag** 45 / 80, horizontal cap ~120° on ultrawide | 1.4 |
| `aim.fov_deg` | 48 absolute | **flag** relative: base × 0.8 | 1.4 |
| `fov.sprint_kick_deg` | 4.0 | 3-5 (keep 4); fall half-life 0.4-0.5 s | 1.4, 3.2 |
| `fov.kick_half_life_s` | 0.25 | 0.25-0.35 rise, separate 0.45 fall | 3.2 |
| `orbit.smoothing.rotation_half_life_s` | 0.04 | **flag** 0 for mouse, 0.02-0.04 gamepad only | 2.1 |
| `orbit.smoothing.position_half_life_s` | 0.08 | 0.08 horizontal; **flag** add vertical ~0.2 (gait bob filter) | 2.1 |
| `orbit.recenter_after_s` | 2.5 | 2.5 (slider 1.5-6, toggle) | 3.2 |
| `orbit.recenter_max_rate_deg_s` | 60 | 45-60 (30 reduce motion) | 2.1, 3.2 |
| recenter acceleration | none (half-life only → velocity jumps from 0 to the cap) | **flag** add `recenter_max_accel_deg_s2` ≈ 150 / ease-in 0.4 s | 3.2 |
| `orbit.pitch_deg` | −70 / 75 | ok; no automatic pitch in orbit | 3.2 |
| `shake.max_angle_deg` | 2.5 | ok as cap; landings 0.5-1 | 3.2 |
| `shake.max_offset_m` | 0.04 | **flag** 0-0.01 (translational shake is bad in 3D) | 3.2 |
| `shake.frequency_hz` | 18 | ok (10-18, smoothed noise); roll share ≤ 0.5° | 3.2 |
| `shake.decay_per_s` | 1.6 | ok (trauma ≤ 0.6 s from full); shake = trauma² | 3.2 |
| `wind.max_angle_deg / frequency_hz` | 0.3 / 0.4 | **flag** default off or ≤ 0.15°, aperiodic (0.4 Hz is in the 0.2-0.4 Hz VIMS peak) | 3.1 |
| `collision.ease_out_half_life_s` | 0.35 | 0.35-0.5 | 3.2 |
| `blends.default_s` | 0.35 | ok; ≥ 0.35 in reduce motion; exposure snaps on cuts | 3.2, 4.4 |
| `look.sensitivity_x/y` | 0.003 / 0.002 rad per count | **flag (rule of thumb)** 0.172°/count ≈ 7.8 in Source-engine units, very fast at 1600 DPI; consider ~0.0012 rad default with a wide slider | 2.1 |
| `profiles.*.motion_blur` | false | keep false; per-object only if ever added | 5 |
| DoF | shots only (design) | keep: off in gameplay, Inspect/Photo/Shots only, focus pulls ≥ 0.3 s | 5 |
| bloom | on Medium+ | keep, subtle energy-conserving, slider | 5 |
| chromatic aberration / grain / vignette | none | keep none in gameplay | 5 |

### sky.ron / exposure

| Key | Current | Recommended | Section |
|---|---|---|---|
| `exposure.day_ev100` | 13.5 | **flag** 14.5-15 (+ compensation curve if the art wants brighter) | 4.3 |
| `exposure.night_ev100` | −1.5 | keep | 4.3 |
| auto exposure | none (scheduled only) | add `AutoExposure` as ±2 EV offset around the schedule; brighten 2.5-3 EV/s, darken 0.8-1 EV/s, filter 0.10-0.90, centre-weighted mask | 4.4 |
| night look | moon colour tint | perceptual mesopic/scotopic post step below ~3 cd/m² adapted | 4.4 |
| fog comment | "1/50" | **flag** comment wrong: Bevy uses 5 % | 6.2 |
| fog presets | clear 14 km, haze 2.6 km, fog 280 m | keep; add mist ≈ 1.2 km | 6.2 |
| lightning | (weather) | ≤ 3 flashes/s, reduce-motion softening | 7 |

### terrain.ron / LOD

| Key | Current | Recommended | Section |
|---|---|---|---|
| `lod_distances_m` | 240 / 480 / 900 fixed | per-chunk from baked max error: d = δ·K/ε, ε = 1 px (High/Ultra), 2 px (Low/Medium), K from current resolution and FOV | 6.3 |
| `crossfade_margin_m` | 0 | terrain: CDLOD morph over last 15-25 % of each band; props/foliage: 0.25-0.5 s blue-noise dither with TAA; 5-10 % hysteresis | 6.3 |

### Head look-at (new `character.ron` section)

visor-only ±12°; head share 0.8 beyond; head yaw ±60° (hard 70°), pitch −40/+35°; spine adds ±25°; drop target
beyond 85-90° with hysteresis; visor latency 0.10-0.15 s, head +0.05-0.1 s; half-life 0.08-0.12 s alert, 0.25-0.4 s
idle; aim mode lock half-life 0.06 s; idle glances every 3-8 s, dwell 0.5-2 s; walking head-level stabilisation
with fixation 4-8 m ahead; camera-stare ≤ 2-3 s (section 8).

### Reduce motion (one switch, plus individual sliders)

shake 0 % (slider 0-100 %), translation shake 0, FOV kick off, wind sway off, motion blur off, lens effects off,
recenter 50 % speed (+ separate off toggle, delay slider), traversal auto-swing off, look-ahead and framing bias
halved, transitions ≥ 0.35 s with fades, UI animation off, lightning softened, head look-at idle glances halved
(sections 3, 5, 7).

### Verification

- Replay goldens: assert max automatic yaw rate ≤ 60 °/s and acceleration ≤ 200 °/s² when no look input.
- Spectral check: no automatic camera oscillation with energy in 0.1-0.5 Hz above 0.1° (wind, framing, collision
  pumping).
- Playtest 30 min traversal with the SSQ [16]; target "minimal" [17].
- Screenshot spots: valley overview on clear/haze/mist/fog; contrast at 1.5 km 60-80 % on clear.

---

## References

Entries marked † were read (page or abstract) while writing this document; the others are standard references
cited from the literature.

1. † Wikipedia, "Field of view" (citing Traquair 1938; Howard & Rogers 1995; Strasburger 2020; Strasburger &
   Jüttner 2024). https://en.wikipedia.org/wiki/Field_of_view
3. † Strasburger H., Rentschler I., Jüttner M. (2011). Peripheral vision and pattern recognition: a review.
   Journal of Vision 11(5):13. https://jov.arvojournals.org/article.aspx?articleid=2191825
4. † Freedman E.G. (2008). Coordination of the eyes and head during visual orienting. Exp Brain Res
   190:369-387. https://pmc.ncbi.nlm.nih.gov/articles/PMC2605952/
5. † Purves D. et al. (2001). Neuroscience, 2nd ed., "Types of eye movements and their functions".
   https://www.ncbi.nlm.nih.gov/books/NBK10991/
6. † Meyer C.H., Lasker A.G., Robinson D.A. (1985). The upper limit of human smooth pursuit velocity. Vision
   Res 25(4):561-563. https://pubmed.ncbi.nlm.nih.gov/4060608/
7. † Collewijn H., Smeets J.B.J. (2000). Early components of the human vestibulo-ocular response to head
   rotation: latency and gain. J Neurophysiol 84:376. https://journals.physiology.org/doi/full/10.1152/jn.2000.84.1.376
8. † Pozzo T., Berthoz A., Lefort L. (1990). Head stabilization during various locomotor tasks in humans. Exp
   Brain Res 82:97-106. https://pubmed.ncbi.nlm.nih.gov/2257917/
9. † Hirasaki E., Moore S.T., Raphan T., Cohen B. (1999). Effects of walking velocity on vertical head and body
   movements during locomotion. Exp Brain Res 127:117-130. https://ntrs.nasa.gov/citations/20040141864
10. † Stahl J.S. (1999). Amplitude of human head movements associated with horizontal saccades. Exp Brain Res
    126:41-54. https://pubmed.ncbi.nlm.nih.gov/10333006/
11. † Zangemeister W.H., Jones A., Stark L. (1981). Dynamics of head movement trajectories: main sequence
    relationship. Exp Neurol 71:76-91. https://doi.org/10.1016/0014-4886(81)90072-8
12. † Apti A., Kuru Çolak T., Akçay B. (2023). Normative values for cervical and lumbar range of motion in
    healthy young adults. J Turk Spinal Surg. https://jtss.org/article/10.4274/jtss.galenos.2023.33042
13. † Bentivoglio A.R. et al. (1997). Analysis of blink rate patterns in normal subjects. Mov Disord
    12:1028-1034. https://pubmed.ncbi.nlm.nih.gov/9399231/
14. † Abelson M.B., Walker P. (2007). Breaking down the blink. Review of Ophthalmology.
    https://www.reviewofophthalmology.com/article/breaking-down-the-blink
15. Reason J.T., Brand J.J. (1975). Motion Sickness. Academic Press.
16. Kennedy R.S., Lane N.E., Berbaum K.S., Lilienthal M.G. (1993). Simulator Sickness Questionnaire: an enhanced
    method for quantifying simulator sickness. Int J Aviat Psychol 3(3):203-220. https://doi.org/10.1207/s15327108ijap0303_3
17. Stanney K.M., Kennedy R.S., Drexler J.M. (1997). Cybersickness is not simulator sickness. Proc. HFES 41st
    Annual Meeting, 1138-1142. https://doi.org/10.1177/107118139704100292
18. † Diels C., Howarth P.A. (2013). Frequency characteristics of visually induced motion sickness. Human
    Factors 55(3):595-604. https://doi.org/10.1177/0018720812469046 ; abstract:
    https://repository.lboro.ac.uk/articles/journal_contribution/Frequency_characteristics_of_visually_induced_motion_sickness/9346865 ;
    thesis: https://repository.lboro.ac.uk/articles/thesis/Visually_induced_motion_sickness/9480062
19. † Draper M.H., Viirre E.S., Furness T.A., Gawron V.J. (2001). Effects of image scale and system time delay on
    simulator sickness within head-coupled virtual environments. Human Factors 43(1):129-146.
    https://pubmed.ncbi.nlm.nih.gov/11474759/
20. † Lin J.J.-W., Duh H.B.L., Parker D.E., Abi-Rached H., Furness T.A. (2002). Effects of field of view on
    presence, enjoyment, memory, and simulator sickness in a virtual environment. IEEE VR.
    https://doi.org/10.1109/VR.2002.996519
21. † Brandt T., Dichgans J., Koenig E. (1973). Differential effects of central versus peripheral vision on
    egocentric and exocentric motion perception. Exp Brain Res 16:476-491. https://doi.org/10.1007/BF00234474
22. Rolnick A., Lubow R.E. (1991). Why is the driver rarely motion sick? The role of controllability in motion
    sickness. Ergonomics 34(7):867-879.
23. † Ivkovic Z., Stavness I., Gutwin C., Sutcliffe S. (2015). Quantifying and mitigating the negative effects
    of local latencies on aiming in 3D shooter games. CHI '15. https://doi.org/10.1145/2702123.2702432
24. † Kalloniatis M., Luu C. Light and dark adaptation. Webvision. https://www.ncbi.nlm.nih.gov/books/NBK11525/
25. † CIE 191:2010 Recommended system for mesopic photometry based on visual performance
    (https://doi.org/10.25039/tr.191.2010); summary of ranges: Konica Minolta, "What is mesopic photometry?"
    https://sensing.konicaminolta.asia/what-is-mesopic-photometry/
26. † Wikipedia, "Orders of magnitude (luminance)". https://en.wikipedia.org/wiki/Orders_of_magnitude_(luminance)
27. † Wikipedia, "Exposure value" (Table 2, EV100 for typical scenes). https://en.wikipedia.org/wiki/Exposure_value
28. † Wikipedia, "Visibility" (Koschmieder, thresholds, fog/mist/haze, Rayleigh limit). https://en.wikipedia.org/wiki/Visibility
29. † Bevy 0.20.1 sources (local crate registry): `bevy_post_process/src/auto_exposure/settings.rs`
    (`AutoExposure` defaults), `bevy_camera/src/camera.rs` (`Exposure`, EV100 presets, `exposure()`),
    `bevy_pbr/src/fog.rs` (`REVISED_KOSCHMIEDER_CONTRAST_THRESHOLD = 0.05`). https://github.com/bevyengine/bevy
30. † Epic Games, Unreal Engine docs, "Make Camera Exposure Settings" (Low/High percent, Speed Up/Down).
    https://dev.epicgames.com/documentation/en-us/unreal-engine/BlueprintAPI/Utilities/Struct/MakeCameraExposureSettings
31. Lagarde S., de Rousiers C. (2014). Moving Frostbite to physically based rendering. SIGGRAPH course notes.
    https://seblagarde.files.wordpress.com/2015/07/course_notes_moving_frostbite_to_pbr_v32.pdf
32. Jensen H.W., Durand F., Stark M., Premože S., Dorsey J., Shirley P. (2001). A physically-based night sky
    model. SIGGRAPH 2001. https://doi.org/10.1145/383259.383306
33. Thompson W.B., Shirley P., Ferwerda J.A. (2002). A spatial post-processing algorithm for images of night
    scenes. Journal of Graphics Tools 7(1):1-12.
34. Campbell F.W. (1957). The depth of field of the human eye. Optica Acta 4(4):157-164.
35. Campbell F.W., Westheimer G. (1960). Dynamics of accommodation responses of the human eye. J Physiol
    151:285-295.
36. Spencer G., Shirley P., Zimmerman K., Greenberg D.P. (1995). Physically-based glare effects for digital
    images. SIGGRAPH 95. https://doi.org/10.1145/218380.218466
37. Cutting J.E., Vishton P.M. (1995). Perceiving layout and knowing distances. In Epstein & Rogers (eds.),
    Perception of Space and Motion, Academic Press, 69-117.
38. † Rensink R.A., O'Regan J.K., Clark J.J. (1997). To see or not to see: the need for attention to perceive
    changes in scenes. Psychological Science 8(5):368-373. https://doi.org/10.1111/j.1467-9280.1997.tb00427.x
39. † Watson B., Walker N., Hodges L.F. (2004). Supra-threshold control of peripheral LOD. ACM TOG 23(3).
    https://doi.org/10.1145/1015706.1015796
40. † Schwarz M., Stamminger M. (2009). On predicting visual popping in dynamic scenes. APGV 2009.
    https://michael-schwarz.com/research/publ/files/popping-apgv09.pdf
41. Luebke D., Reddy M., Cohen J., Varshney A., Watson B., Huebner R. (2002). Level of Detail for 3D Graphics.
    Morgan Kaufmann.
42. Strugar F. (2009). Continuous distance-dependent level of detail for rendering heightmaps (CDLOD). Journal
    of Graphics, GPU, and Game Tools 14(4):57-74.
43. Yantis S., Jonides J. (1984). Abrupt visual onsets and selective attention: evidence from visual search.
    J Exp Psychol Hum Percept Perform 10(5):601-621. https://doi.org/10.1037/0096-1523.10.5.601
44. † Tatler B.W. (2007). The central fixation bias in scene viewing. Journal of Vision 7(14):4.
    https://doi.org/10.1167/7.14.4
45. W3C, WCAG 2.2 Understanding documents: 1.4.3 Contrast (Minimum), 1.4.11 Non-text Contrast, 2.3.1 Three
    Flashes or Below Threshold. https://www.w3.org/WAI/WCAG22/Understanding/
46. Okabe M., Ito K. (2002). Color Universal Design (CUD): how to make figures and presentations that are
    friendly to colorblind people. https://jfly.uni-koeln.de/color/
47. Birch J. (2012). Worldwide prevalence of red-green color deficiency. JOSA A 29(3):313-320.
    https://doi.org/10.1364/JOSAA.29.000313
48. † Nesky J. (2014). 50 Game Camera Mistakes. GDC 2014. https://www.youtube.com/watch?v=C7307qRmlMI ;
    https://www.gamedeveloper.com/design/video-50-common-game-camera-mistakes----and-how-to-fix-them
49. Haigh-Hutchinson M. (2009). Real-Time Cameras: A Guide for Game Designers and Developers. Morgan Kaufmann.
50. † Keren I. (2015). Scroll Back: the theory and practice of cameras in side-scrollers. GDC 2015 / Game
    Developer. https://www.gamedeveloper.com/design/scroll-back-the-theory-and-practice-of-cameras-in-side-scrollers
    (camera window / dead zone and lerp smoothing, cf. `dead_zone_m`, `look_ahead`).
51. † Eiserloh S. (2016). Math for Game Programmers: Juicing your cameras with math. GDC 2016.
    http://www.mathforgameprogrammers.com/gdc2016/GDC2016_Eiserloh_Squirrel_JuicingYourCameras.pdf
52. † Arazi D. (2019). Creating a deeper emotional connection: the cinematography of 'God of War'. GDC 2019
    (Santa Monica Studio; no-cut camera). https://gdcvault.com/play/1025986/
53. † Sheahan D. (2019). Concrete Jungle Gym: building traversal in 'Marvel's Spider-Man'. GDC 2019 (Insomniac;
    camera for speed in traversal). https://gdcvault.com/play/1026422/
54. † Game Accessibility Guidelines: (a) "If the game uses field of view, allow a means for it to be adjusted"
    https://gameaccessibilityguidelines.com/if-the-game-uses-field-of-view-3d-engine-only-allow-a-means-for-it-to-be-adjusted/ ;
    (b) "Avoid (or provide option to disable) any difference between controller movement and camera movement"
    https://gameaccessibilityguidelines.com/avoid-or-provide-option-to-disable-any-difference-between-controller-movement-and-camera-movement/ ;
    (c) "Avoid VR simulation sickness triggers" https://gameaccessibilityguidelines.com/avoid-vr-simulation-sickness-triggers/
55. † Microsoft, Xbox Accessibility Guideline 117: Visual distractions and motion settings.
    https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-117-visual-distractions-motion
56. Campbell F.W., Robson J.G. (1968). Application of Fourier analysis to the visibility of gratings. J Physiol
    197:551-566. https://doi.org/10.1113/jphysiol.1968.sp008574
57. Lisberger S.G., Morris E.J., Tychsen L. (1987). Visual motion processing and sensory-motor integration for
    smooth pursuit eye movements. Annu Rev Neurosci 10:97-129.
58. Bahill A.T., Clark M.R., Stark L. (1975). The main sequence, a tool for studying human eye movements. Math
    Biosci 24:191-204.
59. McKee S.P., Nakayama K. (1984). The detection of motion in the peripheral visual field. Vision Res
    24(1):25-32.
60. Ooi T.L., Wu B., He Z.J. (2001). Distance determined by the angular declination below the horizon. Nature
    414:197-200.

(Reference number 2 is folded into 1; Hirvonen M. et al. (2007), Motorized head impulse rotator for horizontal
vestibulo-ocular reflex: normal responses, Arch Otolaryngol Head Neck Surg, is cited inline in section 2:
https://jamanetwork.com/journals/jamaotolaryngology/fullarticle/484653)
