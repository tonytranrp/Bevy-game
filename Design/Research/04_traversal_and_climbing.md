# 04 Traversal and climbing for the Sentinel

Research for agent M (motion + character): M1 asks for "walking/sprint/jump/climb ... slopes, steps and ledges feel right"
(`Design/Environment Design/08_roadmap.md`). This file compares traversal designs, then fixes a state machine,
numbers, detection recipes, animation and camera rules, and an implementation plan for this codebase.

Tags: **[R]** = from a cited source, **[D]** = derived here (arithmetic shown), **[T]** = tuning proposal (a starting
value for playtests, not a fact). Numbers in brackets like [3] point to the reference list at the end.

Repo baseline (2026-12-08): `controller.ron` capsule r 0.4 m from 0.3 to 1.8 m above the feet, 120 kg,
`max_slope_deg` 45, walk/sprint/crouch 4.0/7.5/1.6 m/s, jump apex 1.1 m, coyote 0.15 s, buffer 0.2 s, extra gravity
free fall +20 / jump fall +15 m/s^2; Sentinel 1.857 m tall. The rigid body never rotates (facing = player yaw).
Groups G1-G3 in `sdk/physics/groups.rs`; `CameraProbe::sweep` shows the Rapier 0.37 `cast_shape` pattern.
Animation pose clips are seek-driven (`sdk/animation/sentinel.rs`); the rig has single-axis knees and elbows.

---

## 1. Traversal design options and a recommendation

### 1.1 The three families

| | Authored ledges / handholds | Climb anywhere + stamina | Hybrid (procedural mantle + classified climb) |
|---|---|---|---|
| Examples | Uncharted 4, Tomb Raider (2013), early AC | BotW / TotK, Genshin Impact | AC Unity, Destiny 2 auto-mantle, Death Stranding |
| Detection | Level-design markup | Any steep collider, filtered by tags | Runtime geometric tests; climb only on classified surfaces |
| Animation | Best: poses per handhold spacing (ND mocapped holds on reach rings [4]) | Generic cycle + IK | Mantle clips warped to geometry; climb cycle + IK |
| Content cost | Linear in world size | Near zero; cost moves to stamina tuning | Tags on colliders; ladders on structures |
| Freedom | Designer's route | Total: "every wall climbable" [1] | High on rock, authored on buildings |
| Risk | "Find the yellow paint" | Needs a payoff (BotW's glider was "the crucial ingredient" [1]) | Two code paths; climbability must be readable |

Notes from the sources:

- BotW: climbing, swimming and sprinting drain one stamina wheel; running out on a wall drops Link and deals fall
  damage by height [1][5].
- Naughty Dog tried stamina and free climbing for Uncharted 4 and cut them ("UNCHARTED 4 is not only a climbing
  game", Schatz), keeping authored holds and an analog reach system [4].
- AC Unity merged climb and free-run so the player "can go up, you can go down" anywhere [7]; Cooper's AC3 talk is
  about responsiveness that still reads as weight [6].
- Hoffstetter (Tomb Raider 2013): "No vague traversal geometry"; long straight shimmies are dull [10].
- Death Stranding made terrain the obstacle and gave placeable ladders/anchors; balance under load is its own system [11].
- Shadow of the Colossus turns the grip meter into drama (Fortugno [26]): the model for our exhausted "slip" beat.
  A Short Hike shows the same stamina-gated explore-anywhere loop at small scale [27].
- Mirror's Edge is "all about" flow and momentum [9]: vaults should keep speed even for a slow robot. Framing: Swink's
  control / simulated space / polish model [3]; Pittman's piecewise-gravity arcs [2] already shape our jump.

### 1.2 Recommendation for the Sentinel: hybrid, "heavy and deliberate"

1. **Procedural mantle, vault and step-up on any geometry** that passes the clearance tests in section 4. No markup.
   These moves keep the robot from snagging on rocks, walls and dam railings. They are what "ledges feel right" means
   for M1.
2. **Climbing only on surfaces classified as climbable**: rock faces (terrain rock layer and rock-prop colliders with a
   `Climbable` tag), plus authored ladders and rung lines on the dam, the lookout tower and the village. Smooth
   concrete, metal panels, glass and wet moss are not climbable. Classification is data (a component or group bit),
   not hand-placed handholds.
3. **Stamina-gated climbing** (call it *actuator heat* or *exertion* in fiction; it fits the energy theme). Ledge
   hangs and walkable ledges are rest points.
4. **No climb-anywhere on smooth surfaces**, and no glider in M1.

Reasons:

- **Weight.** A 120 kg robot scaling any face at BotW speed breaks the heavy-character fiction of
  `01_human_locomotion.md`. Slow climbing on rough rock reads as heavy; the same move on a concrete dam wall reads as a bug.
- **Scale.** Verdant Valley is 1.5 km square; authored ledges everywhere are unaffordable, tags per collider are not.
- **Payoff without a glider.** BotW's climb pays off with the glide [1]. Ours pays off with vistas, cliff resources
  (quartz, limestone, the copper mine) and shortcuts; the dam's ladders stay the intended "parkour" structure.
- **Tools later.** Craftable anchors/ladders from the chemistry loop can turn a non-climbable face into a route, as in
  Death Stranding [11]. Keep `SurfaceKind` open for that.
- **Code reuse.** Tnua 0.33 ships `TnuaBuiltinClimb` and an obstacle radar (7.2); mantle and hang are custom anyway.

---

## 2. Movement state machine

### 2.1 States

The states live in `logic/player` as one enum, `TraversalState`, a component (per-frame value, not an event).
`MovementMode` stays the coarse value the animation and UI read, extended with the new modes.

```
            +------------------- Ground ---------------------+
            |  Idle <-> Walk <-> Sprint      Crouch          |
            |  (slope band modifies speed)                   |
            +--+------+------+-----------+--------+----------+
               |      |      |           |        |
             jump  walk off  step-up   mantle/  steep slope
               |   ledge     (auto)    vault     (> 45 deg)
               v      v        |           |        v
            Jump -> Fall <-----+-----------+----- Slide
              |      |   \                        |
        ledge in |   | climbable wall in front    | climbable + input into wall
        hand box |   v                            v
               v  LedgeHang <---> Climb <---------+
               |     |  (climb up a hang)  | (top reached -> ClimbOver mantle)
               +-----+---------------------+---> Land (tiered) -> Ground
                                          Wade (depth band) is a Ground modifier; Swim/Submerged later
```

### 2.2 Transitions, inputs and timings

Inputs exist today: `Move`, `Sprint`, `Jump`, `Crouch`. No new button is required for M1. Context changes what Jump
and Crouch do. **[T]** values unless marked.

| From | To | Trigger (all must hold) | Duration / timing |
|---|---|---|---|
| Ground | Jump | Jump pressed (buffered 0.2 s [R repo]) and no mantle candidate | Tnua jump; apex 1.1 m |
| Ground | StepUp | Moving into an obstacle whose top is 0.3-0.6 m above the feet, top walkable, clearance ok | 0.25 s, no input lock; keeps 80 % of speed |
| Ground | Vault | Sprinting (>= 3 m/s toward it), obstacle top 0.5-1.2 m, thickness <= 0.8 m, landing found on the far side | 0.45 s; exits at 85 % of entry speed |
| Ground | Mantle (low) | Jump pressed, top 0.6-1.2 m, standing room on top | 0.55 s; input locked except cancel in the first 0.1 s |
| Ground | Mantle (high) | Jump pressed, top 1.2-2.2 m, standing room | 1.1 s (heavy); locked |
| Ground | Climb | Climbable face (> 65 deg) in front, move input into it for 0.25 s, stamina >= 20 | 0.4 s enter |
| Ground | Slide | Ground angle > 45 deg (Tnua `max_slope`) for > 0.1 s | until angle < 40 deg for 0.15 s (hysteresis) |
| Ground (at edge) | LedgeHang | Crouch held + move toward a drop >= 1.5 m at a walkable edge | 0.6 s turn-and-lower |
| Jump/Fall | Mantle (air) | Ledge top in the hand window (section 3.1), moving toward it, >= 0.15 s after take-off, vertical speed < +2 m/s | 0.5-0.9 s by height |
| Jump/Fall | LedgeHang | Ledge in the hand window but no room to stand yet, or input not toward it | 0.3 s catch |
| Jump/Fall | Climb | Climbable face in front, falling slower than 8 m/s, stamina >= 20 | 0.3 s catch |
| Jump/Fall | Land | Ground contact (`CharacterMotion.landings` increments) | tiered, section 3.4 |
| LedgeHang | Mantle (from hang) | Jump, or move toward the ledge for 0.2 s, standing room | 1.2 s |
| LedgeHang | shimmy | Move left/right along the edge | 0.8 m/s; stops at edge ends |
| LedgeHang | Climb | Move up/down onto a climbable face under/over the edge | 0.3 s blend |
| LedgeHang | Fall | Crouch (drop), or stamina 0 | instant release |
| Climb | Climb lunge | Jump with move up / sideways | 0.55 s, 1.6 m, 20 stamina |
| Climb | Fall (jump off) | Jump with move away from the wall | backward jump at 60 % jump height |
| Climb | ClimbOver | Hands reach a walkable top (section 4.3), standing room | 1.2 s |
| Climb | Ground | Feet within 0.3 m of walkable ground while moving down | 0.3 s |
| Climb | Fall | Crouch (let go), stamina 0 (0.5 s slip first), or surface ends with no top | |
| Slide | Fall | Ground lost | |
| Slide | Climb | Climbable face and move into it | 0.3 s |
| Any ground state | Wade | Water depth at the feet > 0.3 m (water planned) | modifier, not a lock |

Rules that make it feel fair (Celeste's principle that everything is "fudged a tiny bit in the player's favor" [12]):

- **Context jump:** a mantle candidate turns Jump into a mantle; otherwise jump and keep probing for an air mantle.
  No separate climb button.
- **Grace windows:** the hand window is 0.2 m larger than the animation needs; air mantle stays allowed 0.1 s after
  the body drops below the hand line (ledge coyote).
- **No mantle right after take-off:** Destiny 2 waits ~0.5 s [13]; with a 0.47 s rise we use 0.15 s [T].
- **Buffered inputs** carry through locked moves (Jump in the last 0.2 s of a mantle fires on exit).
- **Anti-exploit:** slide jumps get 60 % height and a 0.3 s cooldown (no jump-climbing 50-degree slopes).

---

## 3. Concrete numbers

### 3.1 Body landmarks and reach (1.857 m robot)

| Landmark (above the feet) | Value | Basis |
|---|---|---|
| Capsule bottom / top | 0.30 / 1.80 m | repo |
| Hip (pelvis) | ~0.98 m | [D] 0.53 x stature, standard anthropometric ratio |
| Chest / shoulder | ~1.30 / ~1.52 m | [D] 0.70 / 0.82 x stature |
| Eye / camera target | ~1.72 m | [D] 0.93 x stature |
| Standing overhead reach (hands) | ~2.35 m | [D] about 1.27 x stature |
| Hands at jump apex | ~3.45 m | [D] 2.35 + 1.1 |
| Jump take-off speed | 4.65 m/s | [D] v0 = sqrt(2 g h) = sqrt(2 x 9.81 x 1.1) |
| Time to apex | 0.47 s | [D] v0 / g |
| Fall back from apex (jump fall gravity 9.81 + 15) | 0.30 s | [D] sqrt(2 x 1.1 / 24.81) |
| Flat sprint jump length | ~5.8 m | [D] 7.5 m/s x 0.77 s |

### 3.2 Step, vault, mantle and grab heights

Heights are **ledge top minus feet**, measured on the ground before the move.

| Band | Range | Move | Reasoning |
|---|---|---|---|
| Auto step | <= 0.30 m | Tnua spring climbs it, no animation | The repo's `step_height_m`. Code stairs top out at 7.75 in = 0.197 m per riser (IRC R311.7.5.1 [14]), so every legal stair and most trail steps fit |
| Step-up | 0.30-0.60 m | Leg lift, no hands | About knee height (0.28 x stature = 0.52 m) [D] |
| Low mantle / vault | 0.60-1.20 m | One or two hands; vault if thin and sprinting | Up to hip-plus (0.98 m) is a "hand plant" height [D] |
| High mantle | 1.20-2.20 m | Two hands, knee on top | Below standing reach 2.35 m less 0.15 m grip. ALS (UE, 1.8 m mannequin) uses a grounded ledge range of 50-225 cm and a ~75 cm reach [15] |
| Jump grab -> hang/mantle | 2.20-3.30 m | Jump, catch, climb up | Hands at apex 3.45 m less 0.15 m grip [D] |
| Out of reach | > 3.30 m | Climb (if climbable) or route around | |

Other limits:

- **Forward reach for detection:** 0.6 m beyond the capsule surface (1.0 m from the body axis). ALS uses ~75 cm [15].
- **Max top slope:** 35 deg (ALS default slope threshold [15]); above that the top is not a standing surface.
- **Standing room:** the full body capsule (radius 0.4, 0.3-1.8 m) must fit on top, set back 0.45 m from the edge.
  If only the crouched capsule fits (0.2 m lower), mantle into Crouch.
- **Vault-only lips:** top depth < 0.45 m and a landing 0.3-2.5 m below the top on the far side.
- **Mantle obstacle speed:** refuse if the obstacle's collider moves faster than 2 m/s (ALS also checks the target's
  speed [15]).

### 3.3 Climbing, hanging and stamina

| Quantity | Value [T] | Notes |
|---|---|---|
| Climb up / side / down | 0.8 / 1.0 / 1.2 m/s | Heavy and deliberate; diagonal input normalised |
| Climb lunge | +1.6 m in 0.55 s | Costs 20; disabled when wet |
| Shimmy on a ledge hang | 0.8 m/s | |
| Hang reach to the next ledge | 0.9 m up, 1.2 m sideways | Jump between hangs |
| Stamina pool | 100 | Upgradable later (actuator upgrades) |
| Regen | 25/s after a 1.5 s delay, only when standing on walkable ground | Genshin Impact uses exactly 100 base, 25/s after 1.5 s [16] |
| Climb moving / holding still | 8/s / 3/s | 100 / 8 = 12.5 s x 0.8 m/s = 10 m of steady climb [D] |
| Ledge hang / shimmy | 1/s / 3/s | Hangs are near-rest points |
| Sprint | 0 in M1 | The region is 1.5 km across; Genshin charges 18/s for sprint [17], BotW also charges. Revisit when combat lands |
| Deep wading (> 0.9 m) | 4/s | Section 3.6 |
| Exhausted | At 0 while climbing: 0.5 s slip, then fall. Climb cannot start below 20 | BotW drops Link and applies fall damage [5] |
| Wet rock (weather wetness > 0.5) | Climb speed x0.6, cost x1.5, no lunge | BotW is known for slipping in rain; we use a deterministic penalty so tests and players can predict it |

Level-design rule [D]: **climbable faces need a rest ledge at least every ~10 m**. Lunges (1.6 m per 20 = 8 m per
bar) buy speed, not range.

### 3.4 Falls and landings

The repo's extra gravity makes **landing speed unreal**: a walk-off fall uses 9.81 + 20 = 29.81 m/s^2, so a 3 m drop
lands at 13.4 m/s, not 7.7 m/s [D]. Tiers therefore use **drop height** (highest body position of the airborne phase
minus the landing position), which gravity tuning cannot move. `01_human_locomotion.md` 7.2's speed tiers convert to
heights with real g; the light tier is raised so the Sentinel's own 1.1 m jump lands without a penalty.

Real-world anchors:

- Parkour athletes land 0.9, 1.8 and 2.7 m drops; rolls spread deceleration longest, stiff landings stop it fastest
  and may raise injury risk (Dai et al. 2020 [18]).
- Trauma cohorts start at > 3 m; severe thoracic/pelvic injury rises through > 6 and > 9 m; > 18 m is usually fatal
  (Nau et al. 2021 [19]).
- Mass raises the energy to absorb (120 kg x 9.81 x 4 m = 4.7 kJ) [D]; powered legs and armour absorb it in fiction.
  We shift human thresholds up ~1.5x and keep the shape: safe band, roll band, damage band.

| Tier | Drop height | Animation / lock [T] | Gameplay [T] |
|---|---|---|---|
| Light | < 1.3 m (covers the 1.1 m flat jump) | additive dip only, no lock | none |
| Medium | 1.3-2.5 m | 0.2 s, cancellable by movement after 0.1 s | none |
| Heavy | 2.5-4.5 m | 0.45 s crouch absorb; roll if moving > 3 m/s | none |
| Hard | 4.5-8 m | 0.9 s knee-and-fist; roll or brace -> 0.5 s | none (servo strain only) |
| Damaging | 8-20 m | 1.2 s | damage lerp 5 % -> 60 % of integrity; roll/brace halves it |
| Critical | > 20 m | collapse, then 2 s reboot | reboot at the last safe position (no death screen in M1) |

- **Brace / roll window:** Crouch pressed within 0.25 s before touchdown = brace. Moving > 3 m/s at touchdown = roll
  (forward). Both are the game analogue of the parkour roll [18].
- **Terminal speed and tunnelling:** a 20 m walk-off drop reaches 34.5 m/s [D]. At 60 Hz that is 0.58 m per step, more
  than the 0.4 m capsule radius. Thin trimesh roofs and the heightfield can be tunnelled. **Cap fall speed at 25 m/s**
  (0.42 m per step) [T], **and** enable Rapier CCD (`Ccd::enabled()`) on the player body.
- Keep `CharacterMotion.air_fall_speed` for audio and camera intensity. Add `air_drop_height`.

### 3.5 Slopes and slides

| Ground angle | Behaviour [T] | Notes |
|---|---|---|
| 0-25 deg | normal | |
| 25-38 deg | uphill speed x(1.0 -> 0.6) linear; no sprint uphill above 30 deg | Lay et al.: uphill and downhill use different control strategies [via 01, ref 35] |
| 38-45 deg | "scramble": uphill x0.4, 3 stamina/s uphill, sprint off | Roughly loose rock's angle of repose; reads as "too steep to walk" |
| 45-65 deg | Slide (Tnua slips above `max_slope`) at up to 8 m/s, steer +-2 m/s sideways, 60 % jumps with a 0.3 s cooldown | Exit below 40 deg (hysteresis) |
| > 65 deg | Wall: Climb if climbable, else Slide/Fall | |

On the heightfield (about 1 m cells in Verdant Valley; TestRegion is 1537 samples over the region) 45 deg is a 1 m rise
per cell, and 65 deg is 2.14 m per cell [D]. Sample the **smoothed** `TerrainQuery::normal_at` over 3 x 3 samples for
bands, not the raw triangle normal from a cast, or bands flicker at triangle seams.

### 3.6 Water (planned)

| Depth at the feet | Band [T] | Effect |
|---|---|---|
| < 0.3 m | Splash | VFX/audio only |
| 0.3-0.6 m (shin-knee) | Shallow wade | speed x0.8, sprint allowed |
| 0.6-1.1 m (knee-hip) | Wade | speed x0.6, no sprint, jump 70 % |
| 1.1-1.5 m (hip-shoulder) | Deep wade | speed x0.4, no jump, 4 stamina/s |
| > 1.5 m | Too deep | The robot cannot swim in M1: a turn-back push plus a short "can't go deeper" beat; later a ballast/thruster upgrade allows bottom-walking or swimming |

Flowing water: flood-safety work uses depth x velocity (old Australian limit 0.4 m^2/s, with large variation by
height and mass [20]). For the heavier Sentinel, **refuse wading where D.V > 1.0 m^2/s** [T]: the rapids, making the
stepping stones and bridge the intended crossings.

---

## 4. Detection

All probes run in `FixedUpdate` after `CharacterSet::Track` (positions are final for this step) and before the next
`Feed`. They exclude the player's own body (`exclude_rigid_body`) and sensors, and use a `TRAVERSAL_PROBE` group
(G4) whose filter is "world geometry" (everything except `PLAYER_BODY` and `CAMERA_PROBE`).
Rapier 0.37: `context.cast_shape(pos, rot, dir, &shape, ShapeCastOptions::with_max_time_of_impact(len), filter)`
returns `(Entity, ShapeCastHit)`. `hit.details` has `witness1` / `normal1` (on the hit collider, world space) unless the
cast started penetrating with `compute_impact_geometry_on_penetration = false`. `intersect_shape` /
`intersections_with_shape` answer "is this capsule free?".

### 4.1 Ledge recipe (mantle, vault, step-up, air grab)

```
fn find_ledge(feet, fwd /*horizontal facing or move dir*/, airborne, cfg) -> Option<LedgePlan>
  // 1. Wall probe: sphere r = 0.25 cast forward from 3 heights (knee 0.5, chest 1.2, head 1.7 above feet;
  //    airborne: also hands 2.2). Keep the LOWEST hit that is a wall.
  for h in probe_heights:
      hit = cast_sphere(feet + up*h, fwd, len = body_r + cfg.reach /*0.4 + 0.6*/, r = 0.25)
      if hit && hit.normal1.y.abs() < cos(60 deg) /*steep*/ && dot(-hit.normal1.xz, fwd) > cos(45 deg):
          wall = hit; break
  else return None
  n = horizontal(wall.normal1)                          // out of the wall

  // 2. Top probe: sphere r = 0.15 cast DOWN from above the max height, 0.3 m into the wall
  start = wall.witness1 - n*0.3 + up*(max_h + 0.5 - (wall.witness1.y - feet.y))   // max_h = 2.2 ground, 3.3 air
  top = cast_sphere(start, -up, len = max_h + 0.5 - min_h, r = 0.15, stop_at_penetration = true)
  if top.toi == 0        -> return None   // started inside: wall continues above max height (or overhang)
  if top.is_none()       -> return None   // no top within the band
  if top.normal1.y < cos(35 deg) -> return None        // not a standing surface
  H = top.witness1.y - feet.y                           // ledge height
  edge = top.witness1 + n*0.3                           // hand line on the lip (refine with a short down ray at the face)

  // 3. Headroom on the way up: sweep the body capsule straight up from its current position to H + 0.05
  if sweep_capsule(feet, up, H + 0.05).hit -> return None     // a ceiling or overhang above the robot

  // 4. Standing room on top: overlap test of the standing capsule at the target
  stand = top.witness1 - n*(body_r + 0.05) + up*0.02
  room = !overlap(capsule_at(stand)) ? Stand : (!overlap(crouch_capsule_at(stand)) ? Crouch : None)

  // 5. Vault test (optional): probe the far side
  far = cast_ray(top.witness1 - n*0.8 + up*0.3, -up, len = 3.0)
  thin = top-depth < 0.8 (two down rays at -n*0.45 and -n*0.8: the second misses or is lower by > 0.3)
  kind = classify(H, thin, speed, room, airborne)      // pure function, section 3.2 table
  Some(LedgePlan { kind, edge, n, stand, height: H, collider: top.entity, local: to_local(top.entity, edge) })
```

`classify` is pure and table-driven from `controller.ron`, so each band edge can be proptested.

### 4.2 Climb-surface recipe

```
fn find_climb_surface(feet, fwd, cfg) -> Option<ClimbSurface>
  hits = [cast_sphere(feet + up*h, fwd, 1.0, r = 0.2) for h in [0.6, 1.2, 1.8]]
  need >= 2 hits; normals within 30 deg of their mean; mean normal steepness > 65 deg (|n.y| < 0.42)
  // overhangs: allow n.y down to -0.25 (about 15 deg past vertical); beyond that no climb (Genshin forbids
  // near-upside-down surfaces [21])
  kind = surface_kind(hit.entity, hit.witness1)        // section 4.4
  require kind.climbable() && !wet_blocked(kind, weather)
  anchor = mean(witness1); Some(ClimbSurface { anchor, normal: mean_n, kind, entity })
```

While climbing, re-run it every step from the hands' height. The Tnua climb `anchor` follows the newest hit, and the
`desired_vec_to_anchor` is `-n * (body_r + 0.15)`. Side motion is done by moving the anchor along the wall tangent
`t = up x n`. Tnua's climb action only drives the vertical axis itself (see 7.2).

### 4.3 Climb top-out

While climbing, run the 4.1 top probe with `min_h = 1.5, max_h = 2.4` relative to the feet. When it finds a walkable
top with standing room, switch to `ClimbOver` (a high mantle from the hang pose). This replaces Tnua's
`hard_stop_up`, which only stops the body.

### 4.4 Surface classification

`SurfaceKind { Rock, RockWet, Dirt, Wood, Metal, Concrete, Ladder, Ice, NoClimb }` lives as a component on collider
entities (props, structures) with a `SurfaceDefaults` fallback. Lookup order:

1. The hit entity has `SurfaceKind` -> use it.
2. The hit entity is the terrain (`TerrainRoot`) -> use the splat layer at `witness1` (dominant layer weight via
   `TerrainQuery::sample` or a layer-to-kind table in `terrain.ron`): rock layer -> `Rock`, else `Dirt`.
3. Otherwise -> `NoClimb` (safe default: untagged things are not climbable, as Hoffstetter's "no vague traversal
   geometry" requires [10]).

Climbable = `Rock | Ladder` (and `Wood` for the village's timber walls if art says so). A collision group bit
(`CLIMBABLE`, G5) on tagged colliders lets the probe filter cheaply. The component stays the source of truth.

### 4.5 Edge cases

| Case | Problem | Handling |
|---|---|---|
| Terrain heightfield | No overhangs; 1 m cells cannot be vertical (6 m in a cell = 80 deg); cast normal = one triangle | Cliff walls are rock-prop colliders on the heightfield; terrain "ledges" are slope breaks found by the same top probe; smooth normals via `TerrainQuery::normal_at` |
| Trimesh colliders | Hollow (a cast starting inside sees nothing); internal edges give bad normals | `stop_at_penetration = true`; `TriMeshFlags::FIX_INTERNAL_EDGES`; prefer convex decomposition for rocks |
| Thin walls, railings | A 0.15 m top sphere can miss a 0.05 m rail | Fallback ray down at the wall face; tops < 0.45 m deep are vault-only |
| Moving platforms | The ledge moves during the mantle; Tnua's climb `anchor` is a world point | Store targets collider-local, recompute every step; refuse above 2 m/s |
| Rounded tops, stacked ledges | Lip normal fails 35 deg; two ledges in reach | Sample the top 0.3-0.5 m in; lowest wall hit wins on the ground, nearest to the hand line in the air |
| Ceiling over a low obstacle | Body pops into the ceiling | Step 3 headroom sweep; crouch-room fallback |
| Tnua radar on terrain | One blip for the whole terrain; `probe_extent_from_closest_point` "may have weird results ... on concave colliders" (Tnua docs) | Radar only as a cheap "something nearby" gate for props; decisions use our casts |

---

## 5. Animation

### 5.1 Approach

Bevy 0.20's animation system plays clips on a graph. It has no built-in root-motion extraction or motion warping
(UE's Motion Warping plugin skews root motion toward named warp targets inside notify windows [22]). The repo already
drives pose clips by **seeking from gameplay-owned phases**. Keep that pattern:

1. Author traversal clips **in place** (root fixed). Export alongside each clip a small **reference curve**: the
   root's path for the reference height (for example the high mantle authored for 1.7 m) and contact windows (hand
   plant, foot plant, release). Store this as RON next to the clip, like `loading_plan.ron`.
2. Gameplay computes the **warped body path** from the detected geometry (4.1) and drives the physics body along it
   (7.3). The animation is sampled at `phase = elapsed / duration`. This is motion warping done on our side: same
   result, no root-motion dependency.
3. **Hand and foot IK** pin contacts to `edge` points during contact windows. The Sentinel's single-axis knees and
   elbows suit an **analytic two-bone solver** with a fixed hinge plane (also recommended in
   `01_human_locomotion.md` sec. 11). `bevy_mod_inverse_kinematics` 0.12 supports only Bevy 0.19 [23]. The two-bone
   solver is ~60 lines of pure maths: put it in `utils/math/ik.rs` and test it.

Warp maths for one window `[t0, t1]` (pure function, `utils/math/warp.rs`):

```
// ref(t): authored root offset from the start; ref_end = ref(t1); target_end = actual target - start
// Translation: per-axis scale on the vertical, skew on the horizontal (UE "Skew Warp" equivalent [22])
s_y      = target_end.y / ref_end.y                    (clamped 0.6..1.6, else pick another clip)
alpha(t) = smoothstep((t - t0)/(t1 - t0))
p(t)     = start + (ref(t).x, ref(t).y * s_y, ref(t).z)       // within the window
          + alpha(t) * (target_end.xz - ref_end.xz)            // horizontal skew error spread smoothly
yaw(t)   = slerp(yaw_start, yaw_of(-n), alpha_rot(t))          // face the wall early: rotation window ends at 40 %
```

Clips beyond the clamp range swap variants (low vs high mantle) rather than stretching.

### 5.2 Clip list (all in place, 60 fps authoring)

| Clip | Length [T] | Contacts / IK (normalised time) |
|---|---|---|
| `step_up` | 0.25 s | lead foot on top; legs only |
| `vault_run` | 0.45 s | one hand 0.10-0.28; keeps momentum |
| `mantle_low` (ref 1.0 m) | 0.55 s | hands 0.08-0.35, foot on top 0.30 |
| `mantle_high` (ref 1.8 m) | 1.10 s | hands 0.10-0.70, knee/foot 0.50-0.85; push-up beat 0.45 |
| `hang_catch` / `hang_idle` / `hang_drop` | 0.30 / 2.0 loop / 0.20 s | hands pinned; 4 cm catch jolt |
| `shimmy_l/r` | 0.75 s per 0.6 m | hand-over-hand; phase from distance |
| `hang_climb_up` / `climb_over_top` | 1.20 s | `mantle_high` variants from a hang |
| `climb_enter_ground` / `_air` | 0.40 / 0.30 s | hands, then feet |
| `climb_idle` + `climb_up/down/side` | 2.0 loop; 1.25 s per 1.0 m | diagonal pairs; phase = distance / stride |
| `climb_lunge` / `climb_slip` | 0.55 / 0.50 s | release 0.10, catch 0.45 / hands drag |
| `land_medium/heavy/hard/roll` | 0.2 / 0.45 / 0.90 / 0.75 s | feet IK; hard = knee + fist; roll keeps 70 % speed |
| `slide_enter` / loop / `slide_exit`, `brace_air` | 0.25 / loop / 0.30 s, pose | feet on the slope |
| Wade | additive layer | higher knee lift, scaled by depth band |

### 5.3 Procedural climbing limbs

On rock there are no authored holds. Each limb has a nominal offset in wall space (hands +-0.28 m lateral, +0.55 m
above the chest when reaching; feet +-0.2 m, -0.9 m). Each step a limb moves when its pinned hold is > 0.45 m from its
nominal point. Only one limb of a diagonal pair moves at a time. The new hold is the best ray hit in a 0.3 m grid
around the nominal point, scored by distance and normal. This is the standard pattern of procedural climbing tutorials
(for example Bertoa's UE5 climbing system [24]). Uncharted 4's authored reach rings [4] are the high-end alternative and
not affordable here. Ladders use fixed rung spacing (0.30 m) and no search.

### 5.4 Body alignment

The physics body never rotates. Visual alignment happens on the player's yaw and a visual-only lean:

- **Facing:** during mantle/hang/climb, `facing.rs` takes `yaw_of(-n)` (wall normal) as the wanted facing, using the
  rotation window above. The camera does not steer it.
- **Lean:** climbing tilts the visual root to the wall's pitch, clamped to +-20 deg. The capsule stays upright.
- **Distance:** Tnua's climb `desired_vec_to_anchor` holds the capsule 0.15 m off the wall. IK closes the remaining gap
  to the holds.

---

## 6. Camera rules per state

The camera stack (`CameraBrain`, orbit/aim modes, springs, sweep collision) exists. Traversal adds **modifiers and
priorities**, not a new rig. Spider-Man's traversal camera was designed explicitly for the sense of speed and power
[8]; for a heavy robot the aim is the sense of weight and the readable next hold.

| State | Rule [T] |
|---|---|
| Step-up / Vault | pivot vertical half-life x2 (no hip pop); no recenter |
| Mantle | pivot = lerp(start, stand target, smoothstep(phase)), not the body; recenter paused |
| Ledge hang | boom 4.5 m, pitch -15 deg (see the drop and the lip); pivot 0.3 m off the wall along `n` |
| Climb | pivot +0.5 m up the wall when moving up (next holds visible); pitch limit +60 deg; boom pushed off the wall; recenter "behind, slightly below" after 1.5 s idle |
| Fall | after 2.5 m of drop, pitch eases 10 deg down over 0.5 s (landing spot visible) |
| Lunge / Land heavy+ | `CameraImpulseRequested` / `CameraShakeRequested` scaled by tier; off with reduce motion |
| Slide | recenter behind the slide at 2x speed; pitch -10 deg |
| Wade deep | pivot +0.2 m; boom clamped above the water |

The camera reads `TraversalState` through the existing `CameraSet` stages; numbers go in `camera.ron`.

---

## 7. Implementation plan for this codebase

### 7.1 Layers and files

| Layer | New / changed | Content |
|---|---|---|
| `utils/math/` | `ik.rs`, `warp.rs`, `traversal.rs` | two-bone IK; warp curve; pure classifiers: `classify_ledge`, `slope_band`, `landing_tier(drop_h)`, `water_band(depth)`, `stamina_step(state, dt)`. No Bevy ECS. Proptested |
| `sdk/physics/` | `traversal_probe.rs` (`TraversalProbe` SystemParam), `surface.rs` (`SurfaceKind`, lookup), `groups.rs` (+`TRAVERSAL_PROBE`, `CLIMBABLE`), `controller.rs` (scheme + command), `config.rs` (+`traversal`, `stamina`, `landing`, `slope`, `water` sections) | Rapier casts and overlap tests; data validation |
| `sdk/physics/actions/` | `mantle.rs` (custom `TnuaAction`) | follows a warped path (7.3) |
| `events/messages/` | `traversal.rs` | facts and refusals (7.4) |
| `logic/player/` | `traversal.rs` (state machine), `stamina.rs`, `landing.rs` | rules; write `CharacterCommand`; send facts |
| `logic/camera/` | traversal modifiers | section 6 |
| `scene/characters/sentinel` + `sdk/animation` | new clip nodes, IK pass, phases | section 5 |
| `scene/ui/hud` | stamina wheel (shows only when not full) | |

`logic` never imports `scene`, and only `sdk` touches Tnua or Rapier, as the architecture requires.

### 7.2 What Tnua 0.33 gives, read from the crate source

From `bevy-tnua-0.33.2/src/builtins/` and `radar_lens.rs`:

| Tnua piece | What it does | Use here |
|---|---|---|
| Walk basis, Jump, Crouch | spring, `max_slope` slip, coyote, platforms; variable jump; `float_offset` | in use; slide = its slip + our speed shaping |
| `TnuaBuiltinClimb` | Keeps a horizontal offset to an `anchor` point. Climbs vertically at `climb_speed * dot(desired_climb_motion, up)` (gravity negated). Optional `desired_forward` and `hard_stop_up/down`. 0.15 s coyote after release. Defaults: `climb_speed` 10, `anchor_speed` 150 | **Climb and LedgeHang** (hang = climb with `hard_stop_up/down` at the hang height and zero vertical motion). Set `climb_speed` 0.8; side motion = move the anchor |
| `TnuaBuiltinWallSlide` / `Dash` / `Knockback` | fall-speed cap on a wall (2 m/s) / fixed burst (80 m/s) / braked impulse | not M1 / not for a heavy robot / water push, impacts |
| `TnuaObstacleRadar` + `TnuaRadarLens` | cylinder sensor listing nearby entities; per blip `closest_point`, `normal_from_closest_point`, `flat_wall_score` (0 floor .. 1 wall), `probe_extent_from_closest_point` (top of a wall), `spatial_relation` | cheap "is anything climbable near?" gate before running our casts; not trusted on the heightfield |
| `TnuaBlipReuseAvoidance` | stops re-grabbing the wall you just left | after jump-off / let-go (0.4 s) |
| `TnuaAirActionsTracker` / counters | counts actions in the air | limit to one air mantle per airborne phase |

**Not in Tnua (custom):** ledge detection and classification, mantle/vault/step-up motion, ledge-hang logic (built on
Climb), stamina, landing tiers and damage, slope speed bands, surface tags, water bands, IK, warping.

### 7.3 The mantle action

Add `Mantle(MantleAction)` to `CharacterScheme`. `MantleAction` implements `TnuaAction<TnuaBuiltinWalk>` like
`TnuaBuiltinClimb` does. In `apply` it cancels the motor's linear velocity, negates gravity, and sets the velocity
toward the next path point. In `influence_basis` it calls `violate_coyote_time`.

```
apply(memory, ctx, motor):
    t = memory.elapsed += ctx.frame_duration
    target_next = path.sample(t + dt)                         // warped world path, re-based on the collider's transform
    v = (target_next - ctx.tracker.translation) / dt          // exact tracking, clamped to 12 m/s
    motor.lin = ctx.negate_gravity() + ctx.adjust_velocity_toward(v, accel = 200)
    if t >= duration -> Finished  (hand back to walk with the exit velocity)
    if blocked (velocity error > 0.25 m for 3 steps) -> Finished + MantleAborted
```

The path goes **up first, then forward** (rise to `H + 0.05` within the first 55 % of the clip, then slide in over the
lip). The capsule never drags across the edge corner, so collisions can stay on.

### 7.4 Messages (`events/messages/traversal.rs`)

Per-frame values stay components: `TraversalState`, `Stamina { value, max, regen_delay_s }`, `LedgeCandidate`
(debug/UI), `AirDrop { start_y, max_y }`. Messages, all facts unless noted:

- `MantleStarted { player, kind: MantleKind /*StepUp | Vault | Low | High | FromHang | ClimbOver*/, height_m }`,
  `MantleFinished { player, kind }`, `MantleAborted { player, reason }`
- `LedgeGrabbed { player, at }`, `LedgeReleased { player, reason: Drop | Mantle | Climb | Exhausted }`
- `ClimbStarted { player, surface: SurfaceKind }`, `ClimbEnded { player, reason: TopOut | Ground | LetGo | JumpOff | Exhausted | SurfaceLost }`
- `StaminaDepleted { player }`, `StaminaRecovered { player }` (on threshold crossings only)
- `PlayerLanded` gains `drop_height_m` and `tier: LandingTier`; `FallDamageTaken { player, amount, drop_height_m }`
  (later handled by `logic/combat` or a health rule)
- `SlideStarted` / `SlideEnded`, `WaterBandChanged { from, to }` (water later)
- Refusals for debug/UI hints: `TraversalRefused { player, reason: NoRoom | TooHigh | NotClimbable | Wet | Exhausted | TooFast }`
  (follows the "every refused order sends a ...Refused fact" convention)

Register them with `register_messages!`.

### 7.5 Tuning (`controller.ron` additions, validated)

```ron
traversal: (
    reach_m: 0.6, probe_heights_m: [0.5, 1.2, 1.7], air_probe_height_m: 2.2,
    step_up_max_m: 0.6, low_mantle_max_m: 1.2, high_mantle_max_m: 2.2, jump_grab_max_m: 3.3,
    max_top_slope_deg: 35.0, stand_setback_m: 0.45, vault_max_depth_m: 0.8, vault_min_speed_mps: 3.0,
    mantle_after_takeoff_s: 0.15, ledge_coyote_s: 0.1, max_target_speed_mps: 2.0,
    durations_s: (step_up: 0.25, vault: 0.45, low: 0.55, high: 1.1, from_hang: 1.2, climb_over: 1.2),
    climb: (up_mps: 0.8, side_mps: 1.0, down_mps: 1.2, wall_gap_m: 0.15, min_wall_deg: 65.0,
            max_overhang_deg: 15.0, lunge_m: 1.6, lunge_s: 0.55, enter_hold_s: 0.25),
    hang: (shimmy_mps: 0.8, drop_to_hang_min_m: 1.5),
),
stamina: (max: 100.0, regen_per_s: 25.0, regen_delay_s: 1.5, climb_per_s: 8.0, hold_per_s: 3.0,
          hang_per_s: 1.0, shimmy_per_s: 3.0, lunge: 20.0, start_min: 20.0, wet_cost_scale: 1.5),
landing: (tiers_m: [1.3, 2.5, 4.5, 8.0, 20.0], brace_window_s: 0.25, roll_min_speed_mps: 3.0,
          damage_at_min: 0.05, damage_at_max: 0.60, terminal_fall_mps: 25.0),
slope: (scramble_deg: 38.0, slide_exit_deg: 40.0, slide_max_mps: 8.0, slide_steer_mps: 2.0,
        slide_jump_scale: 0.6, slide_jump_cooldown_s: 0.3),
```

Validation: bands strictly increasing, `step_up_max_m > body.step_height_m`, `high_mantle_max_m < jump_grab_max_m`,
`terminal_fall_mps * (1/hz) < body.radius_m` (the tunnelling guard from 3.4), all durations > one fixed step.

### 7.6 Tests

Pure (`utils/math`): band edges for `classify_ledge`, `landing_tier`, `slope_band`, `water_band` (each edge +-1 cm);
proptests for warp continuity (p(t0) = start, p(t1) = target, no NaN for degenerate references) and two-bone IK (reach
error < 1 mm inside the reachable shell; elbow stays in its hinge plane); stamina never negative, regen only after the
delay.

Headless Rapier scenarios (extend `sdk/physics/controller_tests.rs`; deterministic fixed steps, no sleeps):

- Boxes 0.29 / 0.31 / 0.59 / 0.61 / 1.19 / 1.21 / 2.19 / 2.21 / 3.2 / 3.4 m: spring step / step-up / low / high
  mantle / jump-grab / refuse; feet end on top within 0.05 m.
- 1.0 m box under a low ceiling: `NoRoom` or crouch mantle. 0.05 m rail at sprint: vault, lands beyond.
- Slopes 34 / 36 / 44 / 46 / 64 / 66 deg on heightfield **and** trimesh: right band; climb only if tagged.
- Drops 1.2 / 1.4 / 2.4 / 2.6 / 4.4 / 4.6 / 7.9 / 8.1 / 21 m: tiers; damage only from 8 m; speed <= 25 m/s;
  30 m onto a 0.1 m trimesh slab: no tunnelling.
- 15 m climbable wall: stamina 0 after ~12.5 s, `StaminaDepleted`, slip, fall; wet: slower, no lunge; top-out:
  `ClimbEnded { TopOut }`.
- Kinematic platform ledge at 1 m/s: mantle ends on it; at 3 m/s refused.

Dev (`--features dev`): probe gizmos (hits, top probe, room capsule green/red, warp path) and
`SENTINEL_TRAVERSAL_GYM=1`, a grey-box course with every band, to judge the M1 "feel right" item by hand.

### 7.7 Order of work for agent M

(1) pure classifiers + config + tests; (2) landing tiers, drop height, terminal speed + CCD (cheap, big "feel" win);
(3) slope bands and slide; (4) probes + step-up and mantles with warping and hand IK; (5) air grab, hang, shimmy;
(6) surface tags, climb, stamina + HUD, top-out, wet penalty; (7) camera modifiers, the gym, retune [T] values;
(8) water bands once `sdk/water` exists.

---

## References

1. Fujibayashi H., Dohta T., Takizawa S. (Nintendo), 2017. "Change and Constant: Breaking Conventions with The
   Legend of Zelda: Breath of the Wild", GDC 2017. https://www.youtube.com/watch?v=QyMsF31NdNc ; summary:
   https://gdad.wiki/wiki/sources/source-botw-breaking-conventions-gdc-2017 ; Thumbsticks write-up:
   https://www.thumbsticks.com/gdc-17-breaking-conventions-breath-of-the-wild/
2. Pittman J. K. (Minor Key Games), 2016. "Math for Game Programmers: Building a Better Jump", GDC 2016.
   https://piratehearts.com/files/Pittman_Kyle_BuildingBetterJump.pdf ; video https://archive.org/details/GDC2016Pittman
3. Swink S., 2008. *Game Feel: A Game Designer's Guide to Virtual Sensation*. Morgan Kaufmann / CRC.
   https://www.taylorfrancis.com/books/mono/10.1201/9781482267334/game-feel-steve-swink
4. Dornbush J. (Naughty Dog), 2022. "Breaking Down UNCHARTED 4's Climbing Evolution" (Yates, Schatz, Broner).
   https://www.naughtydog.com/blog/uncharted_4_climbing_legacy_of_thieves_collection_pc ; and Yates J., Soria A.,
   "Animation Bootcamp: Uncharted 4: Naughty Dog's Animation Workflow / Animation Prototyping", GDC 2017.
   https://gdcvault.com/play/1024309/Animation-Bootcamp-Uncharted-4-Naughty
5. Zelda Dungeon Wiki, "Stamina Wheel" (BotW/TotK depletion effects). https://www.zeldadungeon.net/wiki/Stamina_Wheel
6. Cooper J. (Ubisoft Montreal), 2013/2014. "Animating the 3rd Assassin", GDC 2013 Animation Bootcamp; write-up
   https://www.gameanim.com/2014/02/11/animating-3rd-assassin/
7. Sinha R., 2014. "Assassin's Creed Unity Parkour System Combines Climbing and Free Running" (L. Phord-Toy).
   https://gamingbolt.com/assassins-creed-unity-parkour-system-combines-climbing-and-free-running
8. Sheahan D. (Insomniac Games), 2019. "Concrete Jungle Gym: Building Traversal in Marvel's Spider-Man", GDC 2019.
   https://gdcvault.com/play/1026422/Concrete-Jungle-Gym-Building-Traversal
9. Dahl T., Lagre M. (DICE), 2009. "Creating First Person Movement for Mirror's Edge", GDC China 2009.
   https://www.gdcvault.com/play/1012172/Creating-First-Person-Movement-for ; Remo C., 2008, "The Philosophy of
   Faith: A Mirror's Edge Interview" (N. Channon). https://www.gamedeveloper.com/design/the-philosophy-of-faith-a-mirror-s-edge-interview
10. Hoffstetter T. (Crystal Dynamics, Tomb Raider 2013), 2016. "Traversal Level Design Principles".
    https://www.gamedeveloper.com/design/traversal-level-design-principles ; Gallagher D., Hughes N., 2013,
    "The Reinvention of Tomb Raider", GDC 2013. https://www.gdcvault.com/play/1019118/The-Reinvention-of-Tomb
11. Kojima Productions / 505 Games, 2020. Reddit AMA with A. Sakamoto, H. Sasaki, H. Yoshiike (balance under cargo).
    https://deathstrandingpc.505games.com/en/reddit-ama-session-akio-sakamoto-chief-technical-officer-hideki-sasaki-technical-art-director-hiroaki-yoshiike-lead-level-designer/ ;
    Bycer J., 2021, "A Design Discussion on Death Stranding". https://www.gamedeveloper.com/design/a-design-discussion-on-death-stranding
12. Thorson M. (Extremely OK Games), 2020. "Celeste & Forgiveness" (coyote time, jump buffering, half-gravity apex,
    corner correction, stamina refunds). https://www.maddymakesgames.com/articles/celeste_and_forgiveness/
13. Martinez Amigo D., "Mantle/Ledge grabbing system" (Destiny 2-style mantle criteria, traces, UE5 motion warping).
    https://danimtz.github.io/devpost/Mantle/
14. International Code Council, 2021. International Residential Code R311.7.5.1 Risers (max 7.75 in).
    https://codes.iccsafe.org/s/IRC2021P3/chapter-3-building-planning/IRC2021P3-Pt03-Ch03-SecR311.7.5.1
15. Sixze, ALS-Refactored (Advanced Locomotion System) mantling system: ledge height 50-225 cm grounded, reach ~75 cm,
    slope threshold 35 deg, root-motion source + warping. https://deepwiki.com/Sixze/ALS-Refactored/5.1-mantling-system
16. Genshin Impact Wiki, "Stamina" (100 base, 25/s regen after 1.5 s). https://genshin-impact.fandom.com/wiki/Stamina
17. Genshin Impact Wiki, "Sprinting" (18 per dash, 18/s sprint). https://genshin-impact.fandom.com/wiki/Sprinting
18. Dai B., Layer J. S., Hinshaw T. J., Cook R. F., Dufek J. S., 2020. "Kinematic Analyses of Parkour Landings from
    as High as 2.7 Meters". *J Hum Kinet* 72:15-28. https://doi.org/10.2478/hukin-2019-0123
19. Nau C. et al., 2021. "Falls from Great Heights: Risk to Sustain Severe Thoracic and Pelvic Injuries Increases
    with Height of the Fall". *J Clin Med* 10(11):2307. https://doi.org/10.3390/jcm10112307
20. Cox R. J., Shand T. D., Blacka M. J. (UNSW Water Research Laboratory), 2010. *Australian Rainfall & Runoff
    Revision Project 10: Appropriate Safety Criteria for People*, Stage 1 report P10/S1/006.
    https://arr.ga.gov.au/__data/assets/pdf_file/0005/40487/ARR_Project_10_Stage1_report_Final.pdf ; review:
    Fagundes M. R. et al., "Thresholds of human body stability in water flows", *RBRH*.
    https://www.scielo.br/j/rbrh/a/5PsTTyg3PbQkH4vSyfDbDnR/?lang=en
21. Genshin Impact Wiki, "Climbing" (any surface not requiring near-upside-down hang; climb jump; fall on depletion).
    https://genshin-impact.fandom.com/wiki/Climbing
22. Epic Games, "Motion Warping in Unreal Engine" (UE 5.9 docs: warp windows, Skew Warp, warp targets).
    https://dev.epicgames.com/documentation/unreal-engine/motion-warping-in-unreal-engine?application_version=5.9
23. Kurble, `bevy_mod_inverse_kinematics` 0.12 (version table ends at Bevy 0.19).
    https://docs.rs/crate/bevy_mod_inverse_kinematics/latest
24. Bertoa N., 2023. "Unreal 5 C++ - Climbing System". https://nbertoa.com/2023/06/11/unreal-5-c-climbing-system/ ;
    Pullia A., "Vaulting Component" (capsule sweep + vertical trace + two warp targets). https://pulli.me/projects/vaulting/
25. Clavet S. (Ubisoft Montreal), 2016. "Motion Matching and The Road to Next-Gen Animation", GDC 2016 (background for
    a later locomotion upgrade). https://ubm-twvideo01.s3.amazonaws.com/o1/vault/gdc2016/Presentations/Clavet_Simon_MotionMatching.pdf
26. Fortugno N., 2009. "Losing Your Grip: Futility and Dramatic Necessity in Shadow of the Colossus" (grip meter as
    drama). https://gwern.net/doc/fiction/criticism/2009-fortugno.pdf
27. Robinson-Yu A. (A Short Hike), 2020. "Crafting A Tiny Open World: A Short Hike Postmortem", GDC 2020.
    https://www.youtube.com/watch?v=ZW8gWgpptI8
28. idanarye, bevy-tnua 0.33.2 source (`builtins/climb.rs`, `wall_slide.rs`, `dash.rs`, `crouch.rs`, `radar_lens.rs`)
    and bevy-tnua-physics-integration-layer 0.14.2 `obstacle_radar.rs`, read from the local cargo registry.
    https://docs.rs/bevy-tnua/0.33.2 ; https://github.com/idanarye/bevy-tnua
29. Local sibling research: `Design/Research/01_human_locomotion.md` (landing tiers, two-bone IK on slopes, slope
    biomechanics) and `02_human_vision_and_camera.md`.
