# Bevy game

Rust game on **Bevy 0.20.1** (toolchain pinned to rustc 1.97.1 in `rust-toolchain.toml`).

## Skills

Project-local Bevy skills live in `.claude/skills/` (from github.com/chrisgliddon/bevy-skills, MIT).
Load the `bevy` router skill first on any Bevy task; it points to the right sibling skill.
Bevy changes fast: trust the skills over memory of older Bevy versions.

## Layout

- `src/main.rs` - app entry; adds `DefaultPlugins` and the game plugins.
- Layered tree (stubs, each folder has a doc-only `mod.rs`): `utils` <- `sdk` <- `events` <- `logic` <- `scene`.
  Third-party crates are wrapped only in `src/sdk/`; `scene` may import `logic`, never the reverse.
- `src/player.rs` - `PlayerPlugin`: world/view-model cameras, arm, mouse look, FOV keys.
- `src/world.rs` - `WorldPlugin`: static scene and lights.
- `src/hud.rs` - `HudPlugin`: on-screen control hints.

## Rules

- One `Plugin` per feature module; `main.rs` only wires plugins.
- No `.unwrap()` / panics in systems: use `let ... else { return };`.
- Run `cargo clippy` and `cargo build` before committing.
