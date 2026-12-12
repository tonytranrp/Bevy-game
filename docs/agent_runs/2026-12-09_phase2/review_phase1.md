# Code review, phase 1: commit 65f4d9f (branch infra/integration)

This was a read-only review: nothing was built and nothing was edited. Each finding was traced through its callers, the schedule order and the Bevy 0.20.1 / std sources.
Status values: CONFIRMED = a concrete failing scenario was traced in code. PLAUSIBLE = the mechanism is certain, but the trigger depends on the environment or the data.

Scope covered: sdk/save/** and logic/save/**, sdk/settings/** and logic/settings/**, sdk/input/{settings,rebind,apply}.rs, logic/world/**, scene/world/regions/**, logic/time_weather/**, sdk/physics/controller.rs, logic/player/**, sdk/animation/** (locomotion, rig maths/follow, sentinel graph), scene/characters/player/{spawn,sentinel}.rs, logic/loading/**, sdk/assets/{stages,tracking,embedded}.rs and handles/region.rs, scene/ui/notifications, tests/architecture*, src/scene/order_handlers_tests.rs.

---

## F1: A new session's autosaves destroy the previous session's save (no load path in release builds)
- **Severity:** high
- **Area:** saves/settings
- **Status:** CONFIRMED
- **Where:**
  - `src/logic/save/autosave.rs:31-64`
  - `assets/config/save.ron` (`autosave_slot: 0`, `backups: 2`, `autosave_on_region_entry: true`)
  - `src/logic/save/dev.rs:81` (the only sender of `LoadGameRequested`)
- **Defect:** Only `logic/save/dev.rs` sends `LoadGameRequested`, and it is compiled only with `--features dev`. In a normal build every launch is therefore a new game. The autosaves of that new game then overwrite slot 0:
  - the interval autosave every 300 s;
  - the arrival autosave on every arrival after the first.

  Each write rotates the old file into `.bak1`, then `.bak2`. After `backups + 1 = 3` autosaves the previous session's progress is deleted from disk. The module doc mentions only "rotates into the backups". The real effect is that the save is destroyed.
- **Scenario:**
  1. Session A plays for an hour, so slot 0 holds session A's progress.
  2. The player relaunches and presses Play. This is a fresh start, so `AutosaveGate.loaded == false`.
  3. The player travels three times. Arrivals 2, 3 and 4 each autosave to slot 0.
  4. `slot_0.sav`, `.bak1` and `.bak2` now all hold session B. Session A is gone with no warning.
- **Fix:** Until a "new game / continue" choice exists, do not autosave in a session that did not load a save. Alternatively, write new sessions to a fresh slot, or only rotate when the payloads come from the same "game id". A UUID in `GameSaveV1` that a new game generates and a load restores would do this.

## F2: A section the loader rejects is overwritten on disk with defaults (all key rebinds lost on upgrade)
- **Severity:** medium
- **Area:** saves/settings
- **Status:** CONFIRMED
- **Where:**
  - `src/sdk/settings/persist.rs:79-86`: a `Rejected` section is neither applied nor preserved.
  - `src/logic/settings/load.rs:118-127`: the baseline is the old file text.
  - `src/logic/settings/watch.rs:85-100`: compose, compare and write.
  - `src/sdk/input/settings.rs:67-69`: one conflict refuses the whole `input_bindings` section.
- **Defect:** When a section is rejected, the live defaults stay in place. The next composed text then differs from the baseline, so the writer replaces the player's stored section with the defaults 0.5 s after startup. Nothing asks the player first.
- **Scenario:**
  1. The player rebinds `gameplay.jump` to F.
  2. A later build gives a new action in the gameplay context the default F (or adds F to `reserved_inputs`).
  3. On the first launch of that build, `BindingProfile::validate` reports `Conflict`, so the whole `input_bindings` section is `Rejected`.
  4. `settings.ron` is rewritten with `rebound: {}`. Every rebind is lost. Only `.bak1` keeps it, until the next settings write rotates it out.
- **Fix:** Keep rejected sections in `PreservedSections`, and write them back unchanged until the player changes that section. For input bindings, also consider dropping only the conflicting actions instead of the whole section.

## F3: A failed settings write is never retried, not even by the exit flush (change silently lost)
- **Severity:** medium
- **Area:** saves/settings
- **Status:** CONFIRMED
- **Where:**
  - `src/logic/settings/watch.rs:118-123`: on `Err`, `writer.baseline = Some(text)`.
  - `src/logic/settings/watch.rs:158-161`: the exit flush skips when `baseline == text`.
- **Defect:** After a failed write, the unwritten text becomes the baseline, which marks the change as "on disk". `watch_settings` never retries it. `flush_on_exit` also compares against that baseline, so it skips the write.
- **Scenario:**
  1. The player changes `camera.fov_deg`.
  2. When the debounced write commits, `fs::rename(settings.ron.tmp, settings.ron)` fails. On Windows this is common when Defender, the search indexer or OneDrive has `settings.ron` open without `FILE_SHARE_DELETE`.
  3. `SettingsSaveFailed` is sent, and the baseline becomes the new text.
  4. The player changes nothing else and quits. `flush_on_exit` sees `baseline == text` and writes nothing.
  5. On the next launch the old FOV is back.
- **Fix:** Keep a separate `failed: Option<String>` instead of moving the baseline. Retry with a back-off: once after `debounce_secs * k`, and always in `flush_on_exit`. A loop on a read-only disk can be prevented with a retry cap instead of giving up for good.

## F4: Retrying a stalled loading stage reloads nothing, so it can only stall again
- **Severity:** medium
- **Area:** loading/ui
- **Status:** CONFIRMED (the mechanism); PLAUSIBLE (the trigger)
- **Where:**
  - `src/logic/loading/stages.rs:326`: `Stalled`, then the policy retries or blocks.
  - `src/logic/loading/requests.rs:47,98`: both retry paths call `retry_failed_items`.
  - `src/sdk/assets/stages.rs:139-152`: only `ItemStatus::Failed` items are reloaded.
- **Defect:** A stall means items are still `Loading` and none has `Failed`. Both the automatic retry and the player's Retry call `retry_failed_items`, which skips `Loading` items. No reload is issued: the stage just resumes, stalls again after `stall_timeout_secs`, and ends `Blocked(Stalled)` again. The region stages and `manifests` are not skippable, so the player can only Quit.
- **Scenario:** One `RegionManifest` or glTF load never finishes (a hung loader, or an IO thread that died: the project already hit IO-thread stack overflows). The `manifest` stage stalls, retries twice, then blocks. Every manual Retry repeats the same 30 s stall.
- **Fix:** In `retry_failed_items`, or in a separate retry for stalls, also reload items still in `Loading` when the failure is `Stalled`, using `server.reload(root)`. Optionally re-issue `server.load` with a fresh handle.

## F5: A queued save is captured whenever it becomes ready, even after leaving InGame (player spot dropped)
- **Severity:** low
- **Area:** saves/settings
- **Status:** CONFIRMED (narrow window)
- **Where:**
  - `src/logic/save/requests.rs:115` and `122-136` (`start_saves` captures later, in any state);
  - `src/logic/save/requests.rs:294-303` (`finish_saves_on_exit` captures queued slots in any state);
  - `src/logic/save/game.rs:25-38`.
- **Defect:** `handle_save_requests` accepts a save only in `AppState::InGame`. If that slot is still being written, the request stays queued. It is captured later, possibly in `MainMenu`, `LoadingRegion`, or at app exit from the menu. By then:
  - `CurrentRegion` is `None`;
  - the player is despawned (`DespawnOnExit(InGame)`);
  - `PlayerPlacement.pending` was dropped.

  The save therefore gets `player: None`, and its region and point fall back to `ResumeRegion` or `PendingRegion`.
- **Scenario:**
  1. The arrival autosave of slot 0 is in flight.
  2. A second save of slot 0 is requested (the interval autosave or a manual save), and it is queued.
  3. The player chooses "Main menu" before the first write finishes.
  4. The queued save is captured in `MainMenu` and loses the player's exact position. Loading it puts the player on the teleport point instead.
- **Fix:** Capture at request time, while still `InGame`, and keep the encoded bytes in the queue: the latest bytes per slot win. Or drop queued saves when leaving `InGame`, with `SaveRefused { NotNow }`.

## F6: The sky blend restarts from clear weather after every load (saved weather shown wrong for `blend_secs`)
- **Severity:** low
- **Area:** world
- **Status:** CONFIRMED
- **Where:** `src/logic/world/persist.rs:171-178`; `src/logic/time_weather/weather.rs:192-207`
- **Defect:** `restore` rebuilds `WeatherState` with `new_game`, so `blend_from` is the calm values, and it sets `blend_started_secs = elapsed`. On arrival `state.region == region`, so `enter_region_weather` does not snap the blend.
- **Scenario:**
  1. A save is made during a storm, with `rain = 1` and `wetness = 0.9`.
  2. After loading it, the sky, fog and rain start at 0 and ease to storm values over the storm's `blend_secs` (60 s in the shipped tuning).
  3. During that time `wetness_after` sees low rain and dries the ground, which is wrong.
- **Fix:** On restore, set `blend_from` to the current kind's targets, or snap the blend on the first arrival after a restore. Or save `blend_from` and `blend_started_secs` in `WeatherV1`.

## F7: The save validator does not bound clock or weather times: a crafted save hangs the game or overflows the day counter
- **Severity:** low
- **Area:** world, saves
- **Status:** CONFIRMED (needs a hand-made save; FNV-1a is trivial to recompute)
- **Where:**
  - `src/sdk/save/dto/world.rs:214-221` (only checks that values are finite and ≥ 0);
  - `src/logic/time_weather/weather.rs:133-143` (`advance_to` loop);
  - `src/logic/time_weather/clock.rs:67,93,103` (`u64` additions).
- **Defect, part 1 (hang):** Take `weather.ends_at_secs = -1e300` or `clock.elapsed_secs = 1e300`. In `advance_to`, `at + duration` (duration ≥ 600) is absorbed by the f64 rounding, so `ends_at_secs` never grows. `while ends_at <= now` then loops forever on the main thread.
- **Defect, part 2 (overflow):** `clock.day` near `u64::MAX` overflows `start_day_of_year + day`, `self.day += whole_days` and `self.day + k`. Debug builds panic; release builds wrap.
- **Fix:** In `validate`, require:
  - `elapsed_secs` below a sane cap, for example 1e12;
  - `ends_at_secs` within `[elapsed - max_duration, elapsed + max_duration]`;
  - `day` below a cap.

  As defence in depth, also cap the `advance_to` iterations per frame and use `saturating_add` for the day arithmetic.

## F8: Backup rotation can push a damaged `.bak1` over a good `.bak2`
- **Severity:** low
- **Area:** saves/settings
- **Status:** CONFIRMED
- **Where:** `src/sdk/save/storage/file.rs:148-157`, `195-200`
- **Defect:** `rotate_backups` shifts every `.bak<k>` up one place without checking that it is valid. The validity check only guards the main file (`stage_current`).
- **Scenario:**
  1. The state is: main damaged, `.bak1` damaged, `.bak2` good.
  2. Loading falls back to `.bak2`.
  3. Save 1 sets the damaged main aside, with no rotation.
  4. Save 2 stages the valid main and rotates. The damaged `.bak1` renames over the good `.bak2`, so the last good older version is destroyed.
- **Fix:** In `rotate_backups`, skip or delete invalid backups while shifting (run `check` on each), or compact the list to the valid ones.

## F9: The backup copy and the backup renames are not made durable
- **Severity:** low
- **Area:** saves/settings
- **Status:** PLAUSIBLE
- **Where:** `src/sdk/save/storage/file.rs:133-135` (`fs::copy` into `.bak.tmp`, with no `sync_all`); `148-157` (renames, with no folder sync after them)
- **Defect:** `.tmp` is synced, but the staged backup copy is not. After a power loss with delayed allocation (ext4, APFS), `.bak1` can be empty or garbled while `rotate_backups` already replaced the older good one. The backup is only needed when the main file is bad, so this matters precisely in the crash case it exists for.
- **Fix:** Open `.bak.tmp`, `sync_all()` it before the rotation, and `sync_folder` after the rotation.

## F10: The architecture rule 3 check misses outer `#[allow(..)]` on `mod` items
- **Severity:** low
- **Area:** tests
- **Status:** CONFIRMED
- **Where:** `tests/architecture/rules.rs:190-204`
- **Defect:** Rule 3 bans every `#![allow(..)]`. For an attribute on a `mod` item, though, only `dead_code` is flagged. `#[allow(clippy::pedantic)] mod foo;` and `#[cfg_attr(x, allow(unused))] mod foo;` disable lints for the whole module exactly like an inner `#![allow]`, yet they pass.

  No such use exists in the tree today, so this is a false negative of the guard, not a live violation.
- **Fix:** On `mod` items, flag any `allow(` (also inside `cfg_attr`), and `expect(dead_code`.

---

## Checked and found sound (no finding)

**Saves and settings**
- **Envelope:** the checksum covers the header up to the checksum line plus the payload. The canonical hex parse closes the "+" / upper-case gap. Length, kind and version are checked in the right order.
- **`write_atomic`:**
  - the size cap is applied before writing;
  - tmp, then sync, then read back;
  - a locked current file aborts before anything moves;
  - a newer or damaged file is set aside and never becomes a backup;
  - `fs::rename` replaces atomically on Windows.
- **`read_first_valid`:** no fallback for newer, IO or NoStorage errors.
- **Save job serialisation:** load and write of one slot never overlap, and no deadlock is possible. `poll_saves` handles `swap_remove` correctly.
- **Exit flushes:** both are `Last` + `OnAppExitSystems` and run before `despawn_windows`. The in-flight settings write is awaited before the synchronous rewrite.
- **Settings load:** it runs before `StateTransition`. The graphics profile goes through `CameraProfileRequested`, and that handler is not gated by state. A transient mismatch is never written, because the debounce (0.5 s) is longer than the poll (0.25 s).

**World**
- Region life cycle:
  - `RegionScoped` and `DespawnOnExit` cleanup;
  - `LoadedRegion` is dropped in `leave_region`;
  - `ArrivalOverride` is used once and dropped when stale;
  - pending placement is dropped on exit;
  - `GroundedRegion` is reset.
- Clock: crossing enumeration for multi-day frames, and crossing at the end time.
- Weather: the roll loop terminates for sane data (durations validated > 0).
- Facts: no double `WeatherChanged`, `RegionUnlocked` or `TeleportPointUnlocked`.

**Player and animation**
- The controller holds the press until a fixed step consumes it.
- Fixed-step interpolation uses `overstep_fraction`.
- `place()` fully resets the body.
- `read_back` sign fix, link table and helper maths.
- The locomotion weights sum to 1, and all divisors are validated as positive.
- The animation mask polarity matches Bevy 0.20 (a set bit excludes the group).

**Loading**
- Progress is clamped to 0..=1.
- `LeaveLoadingRequested` is sent once.
- The chained systems get automatic sync points, so `finish_stage` resources exist before the phase advances.

**Order-handler test**
- It counts readers correctly. Its documented blind spots (exclusive systems, observers, read+write systems) have no live instance today.
