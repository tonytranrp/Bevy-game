# Contracts (frozen; COORD edits this file, agents propose changes in MESSAGES.md)

## 1. File ownership

Only the owner edits a path. Everything not listed is frozen for this run (camera code, the front end, the rig
assets, Design docs). If you truly must touch a path you do not own, append a `HEADS-UP` to its owner first, keep
the edit to the smallest possible change, and list it in your final report under "edits outside my area".

| Owner | Paths (relative to the repo root) |
|---|---|
| A | `.github/**`, `Cargo.toml` `[dependencies]` removals and `[dev-dependencies]` (see C8), `src/utils/**`, `src/sdk/input/**`, `src/sdk/assets/**` (except the one C addition in C6), `src/sdk/schedule/**`, `src/sdk/sky/config.rs`, `src/sdk/terrain/config.rs`, `src/sdk/render/**` (except `src/sdk/render/materials/dither_fade*.rs`, owned by C), `src/sdk/audio/**`, `src/logic/lobby/**`, `src/logic/state/**`, `src/logic/loading/**`, `src/logic/frontend/**`, `src/scene/ui/**`, `src/scene/vfx/**`, `src/scene/audio/**`, `assets/config/loading_plan.ron` (except the one C stage in C6), `assets/config/frontend.ron`, new `assets/config/perf_budget.ron`, new `assets/config/ui.ron` (or similar), `tools/mesh_lod/**`, `tests/architecture*` |
| B | `src/sdk/world/**` (except `embedded.rs`, which A moves, see C4), `src/sdk/save/**`, `src/sdk/settings/**` (new persistence files; the existing `camera.rs` struct fields are frozen), `src/logic/world/**`, `src/logic/time_weather/**`, `src/logic/energy/**`, `src/logic/chemistry/**`, new `src/logic/save/**`, new `src/logic/settings/**`, `src/scene/world/**` (regions, props, lighting, dev), `assets/config/{regions,world_clock,weather,energy_sites,recipes}.ron`, new `assets/config/{save,settings,region_visuals,lighting}.ron`, `assets/Regions/**` manifests (RON only, no binary assets) |
| C | `src/logic/player/**` (A converts the input-crate import in `logic/player/input.rs` in the final pass only), `src/logic/character/**`, `src/sdk/animation/**`, `src/sdk/physics/**`, `src/sdk/render/materials/dither_fade*.rs`, `src/scene/characters/player/**`, new `src/sdk/assets/handles/sentinel_rig.rs` + its `CollectionKey` variant + one dispatch arm + one `loading_plan.ron` stage (C6), new `assets/config/{character,controller}.ron`, new `tests/rig_golden/**` |
| shared, append-only | `src/events/messages/<area>.rs` of your area (add types; never rename or delete existing ones), the `register_messages!` / `register_triggers!` lists in `src/events/mod.rs` (add lines for your own types only, keep them grouped with your area's existing lines), `CLAUDE.md` (edit only the sections about your area; add a section if needed), `README.md` (same) |

Event areas: A = `app`, `ui`, `input`, `loading`, `lobby`, `frontend`, `diagnostics` (new); B = `world`, `energy`,
`chemistry`, `settings`, `save` (new); C = `player`, `character`/`animation` (new). `camera` and `combat` are
frozen (nobody adds or removes there in phase 1).

## 2. Interfaces

**C1. Player placement (B sends, C handles).** `events::messages::player::PlacePlayerRequested { player: Entity, at: Transform }`
and fact `PlayerPlaced { player: Entity, at: Transform }` exist on every branch (commit `f1d4de2`). B sends
`PlacePlayerRequested` with the `at` of `RegionEntered` and of `LocalTeleportCompleted` (and after a save load),
for the entity that has `logic::player::Player`. B never writes the player's `Transform`, velocity or controller.
C writes the one handler: set the transform, zero linear and angular velocity, reset the controller (no carried
jump, no stale ground contact), keep facing from `at.rotation` (yaw only), then send `PlayerPlaced`. B only sends for a player
that exists: if `RegionEntered` / `LocalTeleportCompleted` arrives before any `Player` exists (region entry can
come before the spawn), B keeps the latest pending placement and sends it when `PlayerSpawned` arrives. C must
handle an order that arrives in the same frame as the spawn, and an order for an entity that is not (or no longer)
a player by ignoring it with a `warn!`. Each side tests its own half against the message.

**C2. Jump and Crouch input (exists).** `sdk::input::actions::{Jump, Crouch}`, `bool` output, bound to Space /
pad South and Left Ctrl / pad East in `spawn_gameplay_actions` (commit `f1d4de2`). C reads them in
`logic/player/input.rs` into intents (e.g. `WantsJump`, `WantsCrouch`). A must not rename, remove or rebind them
in phase 1.

**C3. Notifications (B sends, A shows).** `events::messages::ui::ShowNotification { text: String, seconds: f32 }`
exists. A writes its one handler (a toast stack in `scene/ui`, tuning in RON). B may send it, for example to
show refusal reasons (`RegionTravelRefused`, `SiteRequestRefused`, ...), save results and settings errors, from
B's own presentation code (`scene/world/...`). Text is plain English, short, sentence case, no trailing period.

**C4. Embedded config loader (A moves, B and C use).** The shared helper is today
`sdk::world::embedded::{EmbeddedData, install, ...}`. A moves it to `sdk::assets::embedded` (or a better name
under `sdk/assets`) and ports sky, terrain, frontend and loading-plan configs to it. A MUST leave
`src/sdk/world/embedded.rs` as a thin `pub use crate::sdk::assets::embedded::*;` shim with every public name
still resolving, so B's and C's branches keep compiling after the merge. B and C keep importing
`crate::sdk::world::embedded::...`; A removes the shim in the final pass. A must not change the public signatures
of `EmbeddedData` / `install` (adding items is fine).

**C5. Settings sections (B defines, A plugs in later).** B builds settings persistence around a small registry:
a trait or struct (name it e.g. `SettingsSection`) with a stable string key, a version, serialize / deserialize
to a RON value, validation with a fallback, and an apply step. B registers `camera`, `accessibility` and
`graphics`. A, in the final pass, registers an `input_bindings` section for the rebinding profile (C7). B
documents the registration API in `CLAUDE.md` and in its report.

**C6. Sentinel rig asset loading (C adds, A leaves alone).** C adds one `CollectionKey` variant (e.g.
`SentinelRig`), one `AssetCollection` in the new file `sdk/assets/handles/sentinel_rig.rs`, one dispatch arm in
`sdk/assets/stages.rs`, and one stage under "Entering the world" in `assets/config/loading_plan.ron`. A must not
reorder, rename or restructure `CollectionKey`, the dispatch match, or the stage list format in phase 1 (A may
port the plan's loader to C4, which must not change the RON format). Conflicts in these few lines are resolved
by COORD.

**C7. Input rebinding (A).** A implements `RebindRequested` → `BindingsChanged` in `sdk/input` and a
serde-serialisable `BindingProfile` (action name → list of bindings) with validation (no duplicate key on two
actions of the same context unless allowed, every required action keeps at least one binding). Persisting it is
the final pass (C5 section).

**C8. Dependencies.** A removes unused crates. A MUST KEEP: `bevy-tnua`, `bevy-tnua-rapier3d` (C uses them),
`dirs` (B uses it for save and settings paths), `bevy_rapier3d`, `bevy_enhanced_input`, `bevy_asset_loader`,
`bevy_common_assets`, `serde`, `ron`, `bevy_prng` and anything a `use` statement imports on any branch's base
commit. B or C may add a dependency only if nothing in Bevy or the existing stack does the job; append a
`HEADS-UP` to ALL and COORD first with the crate, version, and proof of Bevy 0.20 / rustc 1.97.1 compatibility,
and add it as one line at the END of `[dependencies]` with a comment naming the owner. `tempfile` / `proptest`
style test crates go in `[dev-dependencies]` (A owns that table; B and C ask A with a `QUESTION`, or add one line
at its end with a `HEADS-UP` if A has not answered by their next check).

**C9. Formatting.** The tree is not `cargo fmt` clean today (about 1,500 diffs; lines are written up to about
120 columns). Do NOT run `cargo fmt` on the tree or on files you do not own. Match the surrounding style. COORD
adds a `rustfmt.toml` and formats once after the merge.

**C10. Events: nobody deletes in phase 1.** Unused events are cleaned in the final pass with the full picture.
If you find that an existing event should be renamed or removed, write it in your final report.

## 3. Final pass after the merge (agent A, sent by COORD; listed here so everyone knows)

1. Remove the blanket `#![allow(dead_code, unused_imports)]` / module-wide `expect(dead_code)` (sky, terrain,
   `utils/math`, `events::messages`, `events::triggers`, ...) and fix what they hid.
2. Events audit: wire or delete every event nothing sends or reads; delete `TeleportRequested` leftovers if any.
3. Replace the name-table "one handler" test with a real check over the built app's schedules for every order type.
4. Convert `logic/player/input.rs` to `sdk::input::prelude`, drop its allow-list entry in the architecture test.
5. Remove the `sdk/world/embedded.rs` shim and update every import.
6. Register the `input_bindings` settings section (C5 + C7).
7. COORD then adds `rustfmt.toml` and formats the tree once (C9).
