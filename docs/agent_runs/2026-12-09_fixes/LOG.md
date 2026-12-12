# Agent F (fixes) log, phase 2

Times are UTC. Work list: `docs/agent_runs/2026-12-09_phase2/review_phase1.md` (main checkout board).
Cargo: `CARGO_TARGET_DIR=<main checkout>/target`, `CARGO_BUILD_JOBS=6`.

## 2026-12-09T09:00 start
- Worktree `Bevy game-worktrees/fixes`, branch `phase2/fixes` at 65f4d9f. Board read; RUN-START + CLAIM posted.
- Re-verified against the code (before writing tests):
  - F1 confirmed: only `logic/save/dev.rs` sends `LoadGameRequested`; `AutosaveGate` only skips the first arrival.
  - F2 confirmed: `load_file` drops `Rejected` sections; the composed defaults differ from the baseline -> write.
  - F3 confirmed: `poll_settings_write` sets `baseline = text` on `Err`; `flush_on_exit` compares with it.
  - F4 confirmed: `retry_failed_items` skips `ItemStatus::Loading`; a stall has only `Loading` items.
  - F5 confirmed: `start_saves` captures at write start, in any state.
  - F6 confirmed: `restore` builds `WeatherState::new_game` (calm `blend_from`) and `blend_started_secs = elapsed`.
  - F7 confirmed: `validate` only checks finite/>= 0; `advance_to` has no iteration bound; `day + k` unchecked.
  - F8 confirmed: `rotate_backups` renames every `.bak<k>` up without a validity check.
  - F9 confirmed: `.bak.tmp` copied with `fs::copy`, never synced; no folder sync after the rotation.
  - F10 confirmed: rule 3 only flags `dead_code` attributes on `mod` items.

## 2026-12-09T09:30-10:40 design decisions (all findings coded before the first build: the shared machine is
## loaded by P and M full rebuilds, a test build of `bevy_game` took ~25 min, so edits were batched)
- F10: rule 3 flags any `allow(..)` (also via `cfg_attr`) and `expect(dead_code` on `mod` items; outer
  `expect(other_lint)` on a mod stays allowed (same as the inner rule). Item-level `allow` is clippy's
  `allow_attributes` (warn) business, not rule 3.
- F8: rotation shifts only the run of valid backups in front of the first gap (missing or damaged backup);
  a damaged backup is set aside as `.corrupt-<n>` (consistent with the main-file policy: never destroy).
  Chosen over "compact all valid backups" (needs mixed up/down renames; more crash windows).
- F9: `sync_file` (write-open + `sync_all`) on `.bak.tmp` before any rename; `sync_folder_of` after the commit
  and after the rotation. Probe (scratch rustc program on this Windows 11 box): read-only `sync_all` = access
  denied; write-open file OK; folder handle with FILE_FLAG_BACKUP_SEMANTICS + write access -> FlushFileBuffers OK.
  Std only (`std::os::windows::fs::OpenOptionsExt::custom_flags`), no new crate. Folder sync stays best effort.
- F3: `SettingsWriter.failed` (text, retries, retry_at); baseline is NOT moved on failure; retry after
  `retry_secs * 2^k` (new `settings.ron` fields retry_secs 2.0, max_retries 5); a new change starts over;
  exit flush compares against the old baseline so it always tries once more.
- F2: `RejectedSections` (sdk/settings/persist.rs): stored section + live text at load; written back verbatim
  by `compose_keeping` while the live section equals the load-time live text; the first player change of that
  section drops it (live values win from then on). Toast text changed to "defaults for now (the file keeps
  them)". The per-action salvage of input bindings (drop only conflicting actions) is left as a follow-up.
- F5: capture at acceptance: `handle_save_requests` stays a normal reader (the order-handler test cannot see
  exclusive readers); `start_saves` (exclusive, chained right after, same frame, same state) captures and stores
  the bytes; a busy slot keeps the newest bytes; the exit flush writes stored bytes, never captures.
  Consequence: a save requested in the same frame as a load of that slot now writes the pre-load state (the
  state it was asked for); test `one_slot_is_never_read_and_written_at_once` updated accordingly.
- F6: restore sets `blend_from` and the live `WeatherBlend` to the saved kind's targets (save does not hold a
  blend in progress; no schema change).
- F7: `validate` bounds: elapsed <= 1e12 s, day <= 1e9, |weather end - elapsed| <= 1e7 s. Defence in depth:
  `advance_to` stops after 10 000 ends (counts ends, not changes: same-kind rolls do not grow `changes`), then
  draws once from `now` (end = +inf if f64 can no longer move it); clock day sums saturate; day_of_year reduces
  mod 365 before adding.
- F4: `retry_failed_items` -> `retry_unfinished_items`: reloads every item not `Loaded` (failed or still
  loading). `AssetServer::reload` = `load_internal(force = true)` on the existing handle (bevy_asset 0.20.1
  server/mod.rs:776-825): a new load task even while the hung one is pending. Test: a loader whose first call
  awaits `std::future::pending()`.
- F1 (COORD decision applied):
  - Data: `GameSaveV2 { game_id: GameId, world, player }`, payload version 2; migration 1 -> 2 derives the id
    from the v1 payload text (FNV-1a, stable across reads, distinct per save). `GameId::fresh()` = std
    `RandomState` hasher + time (no crate).
  - `SaveSession { game_id, autosave_slot, continue_pending }`; a load adopts the save's id.
  - `SlotDirectory`: startup scan on IoTaskPool (`inspect_slot` = read_first_valid semantics: a slot whose main
    file is damaged but whose backup loads belongs to the backup's game). Damaged-only = Empty, unreadable or
    newer = never touched.
  - New order `AutosaveRequested` (handled by `handle_save_requests`, the one save handler). Rule: configured slot
    if empty/same game, else lowest slot of this game, else lowest empty, else `SaveRefused { NoFreeSlot }`.
    Cached per game. The write task re-checks the owner right before writing (`SaveRefusal::OtherGame`, then
    rescan). Manual saves (`SaveGameRequested`) write the chosen slot (a future save menu must confirm).
  - "Play = continue": `continue_latest_save` on the first MainMenu visit of a session that did not play/load:
    loads the newest slot (file mtime). Play waits while a load runs (`handle_flow_requests` + `SaveJobs::is_loading`).
    The hub has no free spot for a Continue / New game choice without a redesign -> UI follow-up.
  - Dev builds: continue only with `SENTINEL_CONTINUE=1` (agents P/M run automated captures; their runs must
    keep starting at the start region). Release/profiling builds always continue -> HEADS-UP to P.
  - No explicit "new game over the oldest slot" path: with every slot owned by other games, autosaves are
    refused (never overwritten). Needs the UI confirm (follow-up).

## 2026-12-09T09:45 build trouble
- The first `cargo test --no-run` ran 40+ min wall for ~4 min CPU: 16 GB RAM, ~1.2 GB free, P and M each
  building `--features dev` deps in parallel -> swapping. Killed my stale build (sources had changed under it),
  posted a HEADS-UP. From now on one cargo at a time from F.
- Failing-first evidence: the tests could not be run one by one against the old code at this build speed, so
  the base commit 65f4d9f was exported (`git archive`) to the scratchpad and old-API variants of the new tests
  (F1 via arrival autosaves, F2, F3, F4, F5, F6, F7, F8, F10; F9 has no behavioural test that can fail) were
  appended there (`scratchpad/oldtests/apply.py`). One build of that tree shows which fail on the old code.

## Own review (added while waiting for builds)
- R1 crash-at-every-step: test-only crash points in `write_atomic` (`Step::{TmpWritten, Staged, Committed,
  Rotated(k), Done}`, a thread-local panics there, `catch_unwind` in the test): the slot always loads (old before
  the commit, new after), a backup loads when the main is damaged afterwards, the next writes clean up.
  Finding R1a: a `.bak.tmp` left by a crash survives a following write whose main file is damaged (no staging);
  harmless (never read, replaced by the next staging), documented in the test.
- R2 fuzz: envelope (arbitrary bytes, header-shaped garbage, cut files), game payloads (arbitrary text in a valid
  envelope, one-character edits of a real save with the checksum fixed), settings `parse_file` (arbitrary text),
  compose -> parse round trip, rejected-section ride-along property.
- R3 hand-edited settings with comments / trailing commas parse (RON); comments are lost only when the game
  rewrites the file after a change (no rewrite when nothing changed: the baseline is the parsed file).
- R4 unicode + >300-char paths on Windows: write, rotate, read (std switches to verbatim paths itself).
- R5 read-only slot file: Windows refuses the replace -> `Io`, nothing changes; Unix may replace; never half.

## 2026-12-09T10:30 memory
- Commit charge reached ~0.5 GB free; bash forks failed. My base-commit (old tests) build had two bevy_game rustc
  at 7.8 + 6.8 GB private. Killed it and my queued fix build; restarted the fix build as
  `cargo test --bins --no-run` with CARGO_BUILD_JOBS=2 (one bevy_game rustc). The failing-first run of the old
  code is postponed to a quieter moment (same lean flags).

## 2026-12-09T11:05 first results (fix state)
- Lean unit-test build 10:10-10:51 (paging). Running the test exe directly needs `CARGO_MANIFEST_DIR` set (Bevy's
  asset root falls back to the exe folder otherwise): two asset tests "failed" only because of that.
- Real failures fixed:
  - R7 (new finding): `fs::copy` carries a read-only flag from the slot file into `.bak.tmp`; with F9's
    `sync_file` (write-open) the staging failed and left a read-only `.bak.tmp` that blocks every later
    save (copy over a read-only target is refused on Windows) and would make the backups unreplaceable. Fix:
    clear the read-only attribute of the staged copy (Windows only), remove it if the sync fails.
  - test bugs: corrupt-copy names of backups are `.bakN.corrupt-n`; GameSaved facts must be drained each
    iteration (messages live two frames); the arrival autosave saves the pad spot (test now walks + autosaves);
    the NoFreeSlot test now fills every slot with game A instead of shrinking `slots` after the scan (also:
    the autosave rule now only looks at slots < `policy.slots`).
- clippy fixes: `if let` instead of single-arm match (2), auto-deref, `assert!` instead of if+panic, dropped
  an unneeded `expect(dead_code)`.
- `cargo clippy --all-targets -- -D warnings`: clean (11:00, 5 min once memory was free).
- Shell note: the Bash tool's command rewriting ate one level of backslashes inside heredoc'd Python (`\PC`
  regexes); code with backslashes is edited with the Edit tool from now on.

## 2026-12-09T16:30 resumed after the session restart; build lock
- COORD: skip the base-commit failing-first build; each commit body states which test fails without the fix
  and why. Gated build of the fix state under `locks/build`.
- Finding R8 (tooling): two checkouts of the same package sharing one CARGO_TARGET_DIR get the SAME artifact
  names (cargo's metadata hash ignores the path) and dep-info paths are relative, so cargo compares the other
  checkout's artifact mtime with this checkout's sources and can reuse a stale binary. Seen: the architecture
  test binary from the scratch export of 65f4d9f ran in my worktree's `cargo test` (test `old_f10_*` "failed").
  Same risk between the main checkout and any worktree using it as target dir. Mitigation: touch the
  entry files (`src/main.rs`, `tests/architecture.rs`) before a gated build when someone else built in between.

## 2026-12-09T17:32-17:50 gated build + commits
- Gates on the full fix state (build lock held 17:32-17:44; `touch src/main.rs tests/architecture.rs` first, R8):
  fmt check ok; clippy --all-targets -D warnings ok; clippy --all-targets --features dev -D warnings ok;
  cargo test: 564 unit + 57 architecture ok; cargo test --features dev: 572 unit + 57 architecture ok.
- Fixed before that: file.rs had 604 lines (> 600) -> tests moved to `sdk/save/storage/file_tests.rs`;
  `ron::to_string` in `logic/settings/tests.rs` (third party outside sdk) -> `InputBindingsV1::to_ron` (test-only).
- Split into commits per area with the hunk tool (scratchpad/split: -U0 hunks of the final diff assigned to
  areas, each state = base + hunks of the areas so far; the last state was verified byte-equal to the gated
  tree). The intermediate states were fmt-checked, not built (COORD: one gated build; split only if cheap).
  C1 312d9c2 F10 | C2 d1f1436 F8 F9 R7 | C3 2f75317 F3 F2 (+ salvage) | C4 7c287eb F4 | C5 8b96f46 F6 F7 |
  C6 F1 F5 (this commit, with these notes).
- Failing-first: not run against the base commit (COORD: too expensive); each commit body says which test fails
  without the fix and why.

## 2026-12-09T17:50 next: New game / Continue in the hub (COORD approved, hub.rs CLAIMed)
- Order `NewGameRequested` (menu only, not while a load runs; else `NewGameRefused { NotNow }`), handler
  `logic/save/new_game.rs`: `persist::reset_new_game` (restore of an empty WorldSaveV1: clock at the configured
  start, weather seed from weather.ron) + no ArrivalOverride + fresh AutosaveGate + fresh SaveSession with
  `explicit_new_game` -> fact `NewGameStarted`. Toasts in feedback.rs.
- Autosave rule: an explicit new game with no free / own slot reuses the slot with the OLDEST save (COORD F1
  decision); that one write is unguarded (the guard would refuse a foreign slot), later ones are guarded again.
- Hub: a line "Continue: slot <n>" / "New game" under the status + a NEW GAME button (lobby button, same fade
  group) shown only while a save is continued (`SaveSession.continued_from`, set by a successful load).
- Test: new_game_after_continue_starts_over_and_reuses_the_oldest_slot (continue newest slot 0 -> NEW GAME ->
  empty world, no resume point -> autosave goes to the oldest slot 2, slot 0 untouched -> refused in game).
- Note: input_bindings per-action salvage (COORD's "first" item) is already in 2f75317.

## 2026-12-09T20:10-23:30 e2e tests (COORD: travel round trip + save/load in a new region, rebind round trip)
- 1cbe251 hub Continue / New game committed (gates green). DONE posted.
- New `logic/save/e2e_tests.rs`: the real loading runner + app flow (shipped plan, Boot trimmed like the world
  tests): test_region -> travel -> Verdant Valley -> walk + item -> save -> travel back -> load -> "Entering
  Verdant Valley" -> placement at the saved spot, inventory + unlocks restored -> menu -> quit -> new launch
  -> continue -> Play -> "Entering the world" -> same spot.
- Settings: `rebind_round_trips_through_restarts` (rebind -> restart -> rebind back to the default -> restart ->
  defaults; ChangeSettingRequested `input_bindings.gameplay.crouch` -> restart keeps it).
- Finding R9 (from that test): rebinding an action back to its default keys stored it anyway, because
  `InputBindingsV1::from_profile` compared binding lists by order ([South, Space] vs [Space, South]); the
  action then never got later default changes. Fix: compare as sets (`same_bindings`); unit test added.
- Test bug fixed: a fact drained after extra frames was gone (messages live two frames); the e2e test checks the
  slot file instead.

## 2026-12-09T23:35 review_phase2 R2-2, R2-3 (COORD ASSIGN 21:33); R2-7 was already done in 1cbe251
- R2-2: (a) dev runs without SENTINEL_CONTINUE keep the newest save's GameId (`SaveSession.keep_newest_id`, set
  by dev.rs; `adopt_newest_game_id` once after the scan, never after a load/arrival): new world, one slot for
  all dev runs. (b) Autosave refusals are a slot-less fact `AutosaveRefused { reason }` (handler-side, also for
  write-time `OtherGame`); toast "Autosave off: <reason>" once per reason until a save succeeds
  (`feedback::autosave_refusal_is_new`). Tests: autosave refusal tests now on AutosaveRefused;
  dev_runs_keep_the_newest_game_id (dev feature); feedback dedupe unit test.
- R2-3: `SaveSystems` set on the save chain; `handle_flow_requests` runs `.after(SaveSystems)` and treats
  `SaveSession.continue_pending` as loading (Play waits for the scan + decision + load). Test (e2e):
  play_waits_for_the_continue_decision (MainMenu + PlayRequested in the same frame -> the saved region).

## 2026-12-10T00:30 own follow-ups
- Continue fallback (R10, own review): if the newest save's continue load is refused (file changed after the
  scan, region removed from the catalog, ...), the session used to become a new game although older saves
  load fine. Now `continue_after_refusal` tries the next newest (`SaveSession.continuing` / `continue_failed`);
  Play waits for the whole decision (`SaveSession::is_deciding`). Test
  continue_falls_back_to_the_next_newest_save (moved with the NEW GAME test into `continue_tests.rs`: tests.rs
  was at 594 of the 600-line limit).
- Settings toast spam (R11): each retry of a failed settings write (F3) toasted; now one toast until a write
  works again (feedback.rs).

## 2026-12-10T00:47 COORD round 3 (merged infra/integration c98c815 = fast-forward)
1. Target dirs: C: has 24 GB free and the shared target is 33 GB, so a per-worktree target (~10+ GB) would cross
   the 15 GB floor: F stays on the shared target with the R8 touch workaround; proposal + correction posted.
   Hub capture: `SENTINEL_HUB_SCREENSHOT=<file>` (+ `_SECS`, `_EXIT=1`) in hub.rs (dev): capture N s after
   HubIntro::Ready (the region capture only works after an arrival).
2. Keyboard / gamepad for NEW GAME: the UI has no focus navigation anywhere (buttons are mouse; the lobby is
   driven by context actions), so the consistent fix is an action: `hub.new_game` (HubNewGame; N / pad West,
   rebindable, hub context) -> observer -> NewGameRequested; the hint line names it while NEW GAME shows.
3. Travel sweep (e2e): unlocks_and_pads_survive_saves_in_each_region (ridge pad unlocked + save in the test
   region, save in Verdant Valley, load each: own unlocks, pads respawned, local teleport works).
   an_invalid_catalog_can_be_skipped_into_the_fallback_level -> finding R12: with an invalid regions.ron the
   EnteringWorld region stages were unskippable and blocked: Quit only, although CLAUDE.md promises the fallback
   level. Fix: EnteringWorld region_catalog / region_manifest skippable (skip = no region = fallback level);
   EnteringRegion stays unskippable (plan test: "a region cannot load half").
4. Audit: no unwrap/expect/panic outside test code (clippy denies them; the only macros are in cfg(test)
   modules). State scope (Explore agent + checks): gated to GameState::Playing: tick_clock, update_sun,
   advance_weather, update_wind, drive_sky, update_site_outputs, respawn_nodes, complete_refine_jobs,
   send_pending_placement (real-time ground wait), sense_pads (could unlock a point while paused). Reported to M:
   footstep puffs (no DespawnOnExit, age_puffs ungated) in M's footsteps.rs.
- Memory: the default `cargo test` (bin + test rustc at once) hit "LLVM ERROR: out of memory" twice with
  Blender + other agents running (commit free 2.3 GB). New gates_lean.sh: unit tests (`--bins`) and the
  architecture test as separate commands (one bevy_game rustc at a time).

## 2026-12-10T02:45 COORD round 4 (merged infra/integration 062f91d = fast-forward)
- 6. review_phase3.md (board folder, written by a read-only reviewer subagent, checked): R3-1 high P (the
  `region_terrain` stage needs a loaded region: the invalid-catalog skip path stalls again once 0f02828 meets
  feb7632; flow_save_app must filter TerrainBuild), R3-2 high M (speed shaping: frame dt on 60 Hz body velocity),
  R3-3/4/5 low. DONE posted.
- 1. Dust puffs: exact two-line fix posted to M (ASK); F does it only if M is silent for ~60 min.
- 2. Accessibility: `reduce_flashing` + `ui_scale` (0.75..=2.0) in `AccessibilitySettings` and the
  `accessibility` section (serde defaults: old files load; out-of-range ui_scale refused). `scene/ui/scale.rs`:
  `UiScaleRoot` on the toast column, the HUD and the pause menu scales every TextFont below it from its designed
  px (remembered in `BaseFontPx`, never compounded). `scene/ui/frontend/flash.rs`: with reduce_flashing the
  glow pulse keeps 25 % of its swing and the visor ramps over 1.2 s (targets remembered from the frames the
  clips changed the driver, so the ramp finishes after a clip ends).
- 3. Pause SETTINGS panel: `sdk/settings/fields.rs` lists the flat sections' fields from the registry's
  capture text (no section named), cycles bools / steps numbers by 10 %; rows with TOGGLE or - / + send ONE
  ChangeSettingRequested (observer on `Activate`). Test: a_cycle_sends_one_request_and_a_refusal_toasts.
- 4. Pause SAVE GAME panel: one row per slot from `SlotDirectory` (SlotOwner::Game now carries the region): short
  game id / "this game", region name, "5 min ago"; SAVE -> SaveGameRequested { slot }. Tests: pure lines +
  a_save_button_sends_one_save_for_its_slot.

## 2026-12-10T05:20 COORD round 5: audio foundation + lobby music (merged infra/integration 155f18b, fast-forward)
- bevy_seedling 0.9.0 = the Bevy 0.20 line (crates.io max_stable 0.9.0, 2026-11-24; crate source pins bevy_* 0.20,
  Firewheel 0.15). Features cpal/ogg/wav/flac; `firewheel` 0.15 added only for `peak_meter_node` (seedling's
  "effects" pulls every effect node and fft-convolver). One alsa-sys (0.4) in the lock, so Linux links once.
- No device / CI: seedling's cpal start is a `Result` system in PostStartup and Bevy's default error handler
  panics, so `sdk/audio/backend.rs` adds seedling only with a default output device; `cfg(test)` and
  `SENTINEL_AUDIO=off` never do. Seedling's own mock backend is test/profiling-only and spawns a thread, so unit
  tests run the deck/rules without seedling at all.
- Mixer on the `Empty` template: Master (MainBus) -> peak meter -> limiter (headroom = -ceiling, 1.5 dB) ->
  output; Music/Ambience/Sfx/Ui/Vo `VolumeNode` buses follow the `audio` settings section (perceptual faders).
  Seedling registers the peak meter's state but not the node without "effects": registered here.
- Music deck + `MusicCueRequested` (handler scene/audio) + lobby rules (logic/audio, one order per change).
  SoundCueRequested moved onto the Ui pool (silent until audio.ron lists a file: cheap, done).
- Dev run (worktree has a git-ignored copy of lobby.ogg): boot fade 0.02 -> 0.85 over 4 s with the playhead
  moving and the master peak rising -82 -> -35 dBFS; MainMenu 0.85 -> 1.0 over 3 s (peaks -12..-30 dBFS);
  MatchStarting + LoadingGame -> 2 s fade -> idle; AUTO_RETURN to the menu -> re-decode (~0.3 s) then 2 s fade in.
  Loop not observed (runs shorter than the track; seedling RepeatEndlessly). Missing file (renamed, restored,
  sha256 identical): one info line, phase=missing, no error, no toast.
- Settings: `SettingsSection::choices` (camera.shoulder, graphics.profile, graphics.aa_override) -> FieldKind::Choice,
  < / > cycles with wrap. Pause SETTINGS panel rebuilt as tabs per section + pages sized to the text scale (rows
  area 390 px: 12 rows at 1x, 6 at 2x), widths scaled. Dev `SENTINEL_PAUSE_SCREENSHOT`. First capture: the
  display font has no - + < > [ ] glyphs (boxes): symbol buttons now use Bevy's default font, the open tab gets
  the accent border.
