# STATUS B (World and persistence)

- Phase 1 done. Branch infra/world: d525146 (B1-B6), efbb2f4 (review + runtime fixes), 6a6dcc8 (log).
- Last gates (efbb2f4 code): clippy -D warnings clean (default + dev); cargo test 378 passed; cargo test
  --features dev 379 passed.
- Runtime (B7): placeholder ground (Verdant Valley), TestRegion terrain at noon / dusk / 240x clock, sky follows
  clock + weather; save -> restart -> load exact; settings change -> restart -> loaded. Screenshots and logs in
  target/b7/.
- Report: given to COORD as the final reply (the harness refuses report files for subagents); decisions and
  numbers in docs/agent_runs/2026-12-08_world/LOG.md (committed).
- C5 API (for A's final pass): `impl SettingsSection for X { KEY, VERSION, type Data, capture, validate, apply,
  set_field (settings_fields! macro), migrate }` then `app.register_settings_section::<X>()` (or
  `register_settings_section_with::<X>(apply_fn)`), src/sdk/settings/registry.rs; documented in CLAUDE.md.
- Open questions / suggestions for COORD: a new-game vs continue choice in the menu (autosave slot policy);
  `PlacePlayerRequested` has no handler on this branch until C's merges (C1).
