# LOG — front-end hand-off

## 1. Mandatory reading (one line each: what I took from it)

### Repo rules
- `CLAUDE.md`: five layers (utils <- sdk <- events <- logic <- scene), third-party crates only in sdk, events = types only, `...Requested` = one handler, no unwrap/expect/panic in systems, keys only in sdk/input, no tuning numbers in systems, DespawnOnExit, set_if_different.
- `README.md`: screen flow (Boot -> Hub -> Entering the world -> InGame), loading plan schema/runner/UI split, input flow, event naming, file tree to update in docs.

### Project skills (.claude/skills)
- `bevy/SKILL.md`: router; 0.20 cardinal rules (MessageReader, On<Add<T>>, ui_widgets::Button, FontSize::Px, WESL, set_if_different).
- `bevy-animation` (+ animation-graph, animation-events, curves-and-tweening, state-machines, principles-easing-and-timing): AnimationGraph::new/add_clip, AnimationGraphHandle on the player entity, `#[derive(AnimationEvent)]` + `clip.add_event` fires on the player, `On<E>` + `trigger().target`, AnimatableCurve/AnimatableKeyframeCurve not in prelude, curves in `bevy::curve`, animation runs in PostUpdate (AnimationSystems) before transform propagation.
- `bevy-ui` (+ gotchas, text, interaction, layout): ui_widgets::Button + Hovered/Pressed + Activate, InteractionDisabled, TextFont{FontSize::Px}, BorderRadius in Node, UiTransform for non-layout motion, no TextBundle.
- `bevy-ecs-components`: On<Add<T>>, required components, Resource != Component on one type.
- `bevy-ecs-queries`: iter_many -> Result (.matched()), Without<IsResource> for broad queries.
- `bevy-ecs-systems` (+ state-schedules): sub/computed states, OnEnter/OnExit, set_if_different, run conditions `.and_then`, DespawnOnExit.
- `bevy-core-concepts`: schedules (PostUpdate for reactive work), auto sync points, chain_weak in built-in sets.
- `bevy-cameras`: `bevy::camera::Hdr`, Tonemapping, AmbientLight per camera, camera order, IsDefaultUiCamera.
- `bevy-pbr-materials`: StandardMaterial emissive, bloom luma is linear (raise emissive), lights `shadow_maps_enabled`.
- `bevy-rendering`: built-in renderer; post-process systems in Core3d; tonemapping opt-ins.
- `bevy-vfx`: hanabi 0.20 API (EffectAsset, SpawnerSettings, ParticleEffect), HanabiMainCamera; needs compute shaders -> STUB wrapper only here.
- `bevy-audio` (+ spatial-web-and-seedling): seedling owns audio (Bevy audio off); cue hooks must be headless-testable -> STUB wrapper only.
- `bevy-input-actions`: actions not raw keys; focus/capture policy; contexts.
- `bevy-a11y` (+ visual-cognitive-motion): reduced motion = no camera auto-motion, no pulsing/flash, instant or crossfade alternatives; flash safety.
- `bevy-assets`: load_builder, LoadState predicates, glTF `#Scene0`, `Assets::get_mut` -> AssetMut emits Modified only on DerefMut.
- `bevy-testing` (+ app-and-time, messages-observers-and-async): minimal App, ManualDuration time, MessageCursor reading, observers via world.trigger, no sleeps.
- `bevy-migration-0-19-to-0-20`: On<Add<T>>, Pressed/Hovered, set_if_different, Tonemapping::Linear vs None.

### Crate sources (Bevy 0.20.1 / BEI 0.27.2)
- `bevy_animation-0.20.1/src/lib.rs`: AnimationClip::{add_curve_to_target, add_event, set_duration}; events at clip end fire on the finishing tick; `AnimationEntityMut` = EntityMutExcept<(AnimationTargetId, AnimatedBy, AnimationPlayer, AnimationGraphHandle)>; `animate_targets` only writes properties of active curves (stopped clips leave values in place); `advance_animations` uses `Res<Time>` (virtual).
- `bevy_animation-0.20.1/src/animation_curves.rs`: `AnimatableProperty { type Property; get_mut; evaluator_id }`, `EvaluatorId::Type(TypeId)` for custom properties; `animated_field!` -> `AnimatedField::new_unchecked` which can panic (reflection) -> I use a custom property instead.
- `bevy_animation-0.20.1/src/graph.rs`: AnimationGraph::new / add_clip(handle, weight, parent); graphs are threaded on AssetEvent (clips must exist).
- `bevy_curve-0.20.1`: `Curve<T>{domain, sample_unchecked}`, `EaseFunction` implements Curve<f32> on [0,1]; `Interval::new` is fallible, `Interval::EVERYWHERE`; EaseFunction serde only behind a feature -> own `Ease` enum in the schema.
- `bevy_post_process-0.20.1`: `Bloom` requires `Hdr`, skipped when intensity == 0 (boot look unchanged); `DepthOfField{mode, focal_distance, sensor_height, aperture_f_stops, max_circle_of_confusion_diameter, max_depth}`, perspective only, runs after bloom before tonemapping (Core3d).
- `bevy_ui_render-0.20.1/src/lib.rs`: `ui_pass.after(Core3dSystems::PostProcess)` -> UI drawn by an HDR 3D camera is NOT blurred/bloomed; so the 3D camera can be the UI camera.
- `bevy_ui-0.20.1`: `UiTransform{translation: Val2, scale, rotation}` pivots on the node centre (layout adds `local_center` after scale); `UiGlobalTransform` derefs to Affine2 (physical px), `ComputedNode{size, inverse_scale_factor}`; no subtree opacity component -> own fade (colour alpha).
- `bevy_state-0.20.1`: computed states default `ALLOW_SAME_STATE_TRANSITIONS = true` (would re-run OnExit/OnEnter(FrontEnd) on Boot->MainMenu) -> set false; sub-state takes a pending `NextState` set in the same frame as the parent change ("None -> Some(next)"); DespawnOnExit enabled for computed/sub states automatically; despawn-on-exit and OnExit are unordered inside ExitSchedules.
- `bevy_enhanced_input-0.27.2`: `Binding::AnyKey` = any key, mouse button or gamepad button (input_reader.rs); `sync_context_to_state` works with sub states (`ActiveInStates<C, S: States>`).

### Current front-end code (every line)
- `src/main.rs`, `sdk/schedule/{states,sets,mod,task_pools}.rs`: AppState + GameState registered in SchedulePlugin; GameSet chain.
- `sdk/settings/*`: AccessibilitySettings { reduced_motion }.
- `sdk/input/*`: contexts (Gameplay, Menu, Hub, Loading), Press-condition actions, binding_label handles AnyKey, hub context synced to AppState::MainMenu.
- `sdk/assets/{plan,stages,tracking}.rs`, `assets/config/loading_plan.ron`: embedded + validated plan (error resource, never panic); presentation has preview camera + showcase speed (move/remove).
- `events/mod.rs`, `events/messages/*.rs`: register_messages!/register_triggers! + EventCatalog + dev logging; `ShowcaseSpawned` becomes dead.
- `logic/loading/*.rs`: runner phases Loading -> Holding -> FadingOut -> Leaving; tests pattern (ManualDuration 100 ms, MessageCursor drain).
- `logic/state/*.rs`: single flow handler (`handle_flow_requests`) ordered after LoadingSystems; pause rules.
- `logic/lobby/mod.rs`: ready flags, countdown, observers on HubConfirm/HubBack.
- `scene/ui/**`: boot.rs (Camera2d UI camera order 1, shade gradient, left column title/progress/checklist, version), progress_bar.rs (fill glow BoxShadow), checklist.rs, error_panel.rs, veil.rs (loading veil + transition veil), entering_world.rs, hub.rs (own title/subtitle 104/22 px, red accent, buttons, status, key hints, version), pause.rs, theme.rs, widgets (button, display_text).
- `scene/characters/sentinel/{assembly,showcase,mod}.rs`: boot build-up + preview camera + lights; hub turntable spawns a second copy of the parts.
- `scene/world/levels/hub.rs`, `scene/world/lighting/*`: hub camera (same pose as the boot preview), key + rim light, pedestal.
- `assets/Body/manifest.json` + `Body/Head/Body_Head.gltf`: head part `Body_Head`, pivot (0, 0.662, -0.022) glTF; bbox y 0..0.243 above the pivot, z -0.055..0.16; two materials, no emissive map (red visor lines are in the base colour texture).
- `Pictures/2026-12-02_boot_loading_86pct.png`: the reference boot look (1280x720).

## 2. Checks (raw output, `rtk proxy cargo ...`)

- `cargo test`: `test result: ok. 64 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (32 existing + 32 new).
- `cargo clippy --all-targets`: `Checking bevy_game ... Finished` (0 warnings).
- `cargo clippy --all-targets --features dev`: `Checking bevy_game ... Finished` (0 warnings).
- `cargo build`: `Finished dev profile`; `cargo build --features dev`: `Finished dev profile` (18 min the first time: `bevy/dev` recompiles Bevy).

New tests: sdk/animation/timeline (3), sdk/assets/frontend/validate (10: good file, fallback, parse/version,
numbers, tracks, finish count, continuity, swap+heroes+text, swap time), plan exit policy (1), title binding (1),
fade widget (2), drivers (2), heroes (1), flight maths (1), groups (2), camera rig (1), character turn/visor (1),
logic/frontend headless flow (5: wait for continue + second press ignored, early/dropped presses, watchdog,
return trip -> Ready, reduced motion), scene/ui/frontend headless (3: elements exactly once per visit incl.
Boot->MainMenu carry + return trip, real animation graph title+handoff to lobby with keyframe messages,
docking and boot-layout retire, reduced-motion handoff <= 1 s with no push-in).

## 3. Visual verification (window captures, contact sheets opened with Read)

Captures in `captures/<run>/` (`capture.sh`, `sheets.sh`). `capture_fast.ps1` = the given script writing BMP on a
fixed 0.1 s schedule (the PNG version only reached ~0.22 s per shot: run1 151 shots in 34 s).

- run1 (PNG, full loop boot -> lobby -> ready -> world -> game -> back): flow and messages OK. Seen: visor = white
  blob (emissive 6000 nits far too strong); subtitle flew in from the title's place (boot column reflowed when
  the title left, and the boot spot rect was re-read) -> fixed: rects only recorded while the spot holds its
  element; title+subtitle now change spot in the same frame (1.2 s) so the lobby column settles once.
- run2 (BMP 0.1 s): 160 shots / 16 s. Visor still white at 1500 nits.
- run3: visor 400 nits + colour (1, 0.1, 0.06): red face glow with bright eye slits. Flight 72..80 smooth (no
  jump, no (0,0) frame, no double title). Boot 86-91 % frame vs Pictures/2026-12-02_boot_loading_86pct.png:
  identical layout (title, subtitle, bar, checklist, version, ring, line at same pixels; HDR camera, colours same).
- return1 (auto ready + auto return): InGame -> MainMenu first frame (155) already shows the full lobby in place
  (title, subtitle, version, buttons, character in 3/4, pedestal); frames 155/156 identical; no HandoffStarted.
- reduced1 (`SENTINEL_REDUCED_MOTION=1`): title moment crossfade 0.5 s, no flash, no pulsing; hand-off 0.8 s,
  camera/turn snap while UI is invisible, no push-in. Seen: pedestal still *grew* -> fixed (snaps at half fade).
- final: seen the growth line hide at 100 % parts and reappear for the pulse (1-frame pop) -> fixed (line stays
  until the title moment). Re-captured: smooth throughout. Remaining small things: the glow pulse starts while
  the eased bar still shows 98-99 % (it reaches 100 % ~0.3 s later); the first 2 window frames are white/black
  before the first render (OS, pre-existing).

Saved to `REPO/Pictures/`: frontend_handoff.mp4 (H.264 yuv420p faststart, 10 fps, 118 frames, 11.8 s),
frontend_handoff_sheet.png (frames 36..94 every 0.2 s), frontend_title_moment.png, frontend_lobby.png.
