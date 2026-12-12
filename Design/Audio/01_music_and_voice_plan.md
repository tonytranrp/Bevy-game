# 01 — Music and voice plan (DO LATER)

Status: **foundation built (2026-12-10)**: `bevy_seedling` 0.9 in `sdk/audio` (buses, limiter, `audio` settings
section), a one-file music deck with real-time fades, and the lobby track wired to the lobby states (local file only,
see section 2). Stems, bar-line layer changes, VO and ambience are still to do. Bevy's `audio` feature stays off (see
`Design/Research/09_spatial_audio_and_soundscape.md` section 7 for the mixer, loudness and library research).

## 1. Musical direction: "nature + machine"

The game is a realistic green valley seen through a robot (the Sentinel). The music should say both:

| Side | Sound | Why |
|---|---|---|
| Nature (main) | warm strings, felt / soft piano, nylon acoustic guitar, wooden flute, harp harmonics, soft choir "ooh" | acoustic, breathy timbres read as outdoors and living things |
| Machine (accent) | soft analog synth pads, a gentle plucked synth arpeggio, a low sub pulse, filtered noise "breath" | the Sentinel and the energy sites; keeps it from sounding like a generic fantasy game |

Rules for the natural feel:
- **Slow harmonic rhythm:** one chord every 2 bars (often a drone or pedal note underneath). Fast chord changes feel urban.
- **Open voicings:** fifths, sus2 / sus4 and add9 chords; few tight minor-second clashes.
- **Mode:** major and **Lydian** (the raised 4th sounds like wonder and open sky) for the valley by day. Dorian or
  Aeolian (natural minor) for night, rain and danger. Phrygian only for Ember Caldera.
- **Space:** leave silence and long reverb tails; the valley ambience (birds, wind, river) fills the gaps.

## 2. Lobby music (the first piece to make)

What the lobby shows: the Sentinel on its dock, the green valley behind it at golden hour, the camera hand-off, then
the Ready countdown. Recommended piece:

| Property | Choice |
|---|---|
| Style | ambient orchestral-electronic hybrid; calm, hopeful, a bit of awe |
| Tempo / metre | **76–84 BPM in 6/8** (a slow lilting "rocking" feel, like wind over grass); a 4/4 alternative at 72 BPM works too |
| Key | D Lydian or G Lydian (major with a raised 4th) |
| Rhythm | no drum kit. The pulse comes from a **felt-piano or plucked-synth ostinato in 8th notes** plus a quiet shaker / frame drum on beats 1 and 4 (in 6/8). Percussion only grows in the countdown |
| Length | a seamless loop of **2–3 minutes** (sample-exact loop points), so it does not get tiring while the player sits in the menu |
| Loudness | around **-24 LUFS integrated**, true peak <= -1 dBTP (same targets as doc 09) |

**Chosen reference (2026-12-09):** Nils Frahm, "My Friend the Forest" (pure, close-mic'd felt piano in a gentle
swaying rhythm, low register) and "Sunson" (reed / flute textures and a hypnotic soft synth pulse over a low drone).
That moves the lobby toward: **felt piano first, low register, slow and intimate**, few or no strings, a soft synth
pulse and drone underneath. For now the lobby may use a bought copy of such a track, kept **local only** in
`assets/Audio/Music/_local/` (git-ignored: the repository is public, so it must never be pushed). An original piece
written to this brief replaces it before anything is shared.

**Built as stems** (separate files that play in sync), so the lobby states can add and remove layers:

| Lobby moment (existing state / message) | Music |
|---|---|
| Boot loading screen | stem A only: drone pad + quiet piano motif, low-passed |
| Title moment ("PRESS ANY KEY") | A, the filter opens slowly |
| `HandoffStarted` -> `HandoffFinished` (`HubIntro::Cinematic`, ~3 s) | a short **intro swell / sting** timed to the 3 s camera move, landing on the downbeat of the loop |
| `HubIntro::Ready` (lobby idle) | A + B (strings, guitar) + C (synth arpeggio pulse) |
| `CountdownStarted` / `CountdownTick` | + D (frame drums, rising strings, riser synced to the ticks) |
| `MatchStarting` | final hit / sting, then fade out into the "Entering the world" loading screen |
| Loading screen | stem A of the region's music, or silence + ambience |
| Pause menu | music volume -6 dB and a low-pass filter (the game world "behind glass") |

## 3. Music in the world (sparse and adaptive)

In open-world games, constant music becomes noise. Plan:
- Mostly **ambience** (doc 09) with **music cues** that play on events, then leave silence:
  arriving in a region (`RegionEntered`), dawn and dusk (`DayPhaseChanged`), an energy site powered on (`SitePoweredOn`:
  the big emotional swell), first view of a landmark, and a quiet night theme.
- **Cooldown** of 5–10 minutes of game time between two exploration cues; a cue never restarts in the same spot.
- **Day / night variants** of each region theme (night: fewer instruments, softer, pads and piano).
- **Weather:** rain = the music is low-passed and a bit quieter, fog = more reverb; no separate tracks needed.
- Later (combat / danger, if added): a tension layer that crossfades in on the bar line, never a hard cut.

Per-region palettes (from `Design/Environment Design/04_art_direction.md`):

| Region | Instruments | Mode / feel |
|---|---|---|
| Verdant Valley | strings, piano, flute, nylon guitar, harp | Lydian / major, warm, hopeful |
| Gale Ridge & Sunplains | solo cello, low whistle, wide string pads, wind textures | Dorian, big open skies |
| Ember Caldera | low brass drones, big frame drums, distorted synth | Phrygian, heavy, hot |
| Tidebreak Coast | choir pads, slow swells, bowed metal | Aeolian, misty, melancholic |
| Mossgrove Lowlands | marimba, kalimba, wooden percussion, rain textures | Mixolydian, lush, playful |

## 4. Voice acting (with the friend's voice actors)

Roles to cast (decide which ones are voiced; open question 9 in `08_roadmap.md`):

| Role | What it says | Processing |
|---|---|---|
| Sentinel (player) | mostly non-verbal: effort sounds for jump, landing, hits, lifting; maybe short lines | light "robot" chain in the engine (band-pass + subtle ring modulation + short metallic reverb), so the same takes can be tuned later |
| Visor AI / system voice | onboarding, objectives, "site powered", warnings | cleaner synthetic colour (slight vocoder / formant shift) |
| Lobby / countdown announcer | "Ready", "3, 2, 1", "Entering Verdant Valley" | dry, close |
| NPCs per region (later) | barks and short dialogues | none, natural voices |

**Recording spec to send to the actors:**
- WAV, **48 kHz, 24-bit, mono**, one line per file, no processing (no reverb, no compression; noise reduction only if
  the room is noisy, and then keep a raw copy).
- A quiet, soft-furnished room; a pop filter; mouth 15–20 cm from the microphone.
- Peaks around **-12 to -6 dBFS**, never clipping; 0.5 s of silence before and after each take.
- **3 takes per line** (neutral, more energy, less energy), and a 30 s room-tone file per session.
- File names = line ids: `vo_<role>_<area>_<line>_<take>.wav`, e.g. `vo_ai_valley_sitepowered_01_t2.wav`.

**Script format (in the repo):** a RON or CSV table per role with `id`, `text`, `context / direction`, `max seconds`,
`priority`, `subtitle text`. The game plays lines by id only (`VoiceLineRequested { id }`), so text changes never touch
code and localisation (other languages) can be added later.

**Release / consent:** before using anyone's voice, get a short written agreement from each actor: they allow their
recordings to be used, edited and processed in the game and its trailers, how they are credited, and whether the
recordings may be used to train or generate voices (default: **no**). Keep the signed copies outside the repo.

**Accessibility:** every voice line has a subtitle (on by default for story lines), speaker name and colour, and
direction captions for important off-screen sounds (bevy-a11y conventions).

## 5. Technical plan (when the work starts)

- Library: **`bevy_seedling` 0.9** (the Bevy 0.20 version; Firewheel 0.15), wrapped in `sdk/audio` only (doc 09 7.3).
  Re-check the version on crates.io before adding it.
- Buses: `Master <- { Music, Ambience, SFX, UI, VO }`, limiter on Master at -1.5 dBFS; **VO ducks music by -4 dB
  and ambience by -3 dB** (0.3 s attack, 0.8 s release).
- Music player: all stems of a cue start on the same audio-clock time (sample-accurate); layer changes and
  crossfades happen on the **next bar line** (BPM + metre from the data), never mid-beat.
- Data: `assets/config/music.ron` (embedded + validated like the other configs): cues, stems, BPM, metre, loop
  start / end in samples, fade times, which state or message starts which cue, cooldowns.
- Events (layer rules in `CLAUDE.md`): orders `MusicCueRequested { cue }`, `VoiceLineRequested { id }` (one handler
  each), facts `MusicCueStarted`, `VoiceLineFinished`. The existing STUB order `SoundCueRequested` (front end) moves
  onto the same mixer.
- Settings section `audio`: master / music / ambience / SFX / UI / VO volume, mono downmix, "night mode"
  (compress toward -18 LUFS), subtitles on / off and size.
- Files: `assets/Audio/Music/<cue>/<stem>.ogg` (Ogg Vorbis, 48 kHz, q6–q8, stereo), `assets/Audio/VO/<role>/*.ogg`
  (mono), masters (WAV) in Git LFS under `assets/Audio/_source/`. Each folder has a `CREDITS.md` with the composer /
  actor, source and licence.

## 6. Where the music comes from

In order of preference:
1. **Commissioned or friend-made** (best fit; we own clear rights). Send the composer sections 1–3 + the lobby
   video capture.
2. **Licensed stock music** with a licence that explicitly allows games (check: commercial use, no attribution
   problems, allowed in trailers / streams). Keep the licence file in the folder.
3. **Placeholder only:** any temporary track used during development is marked `PLACEHOLDER` in `CREDITS.md` and
   replaced before release.

Prefer human-made music for release. If generated music is ever considered, check its terms of service for commercial
use first.

## 7. Do-later checklist (in order)

- [x] Add `bevy_seedling` in `sdk/audio` (Bevy 0.20 check), the buses, the limiter and the `audio` settings section.
      (2026-12-10: seedling 0.9 / Firewheel 0.15; no output device or unit tests = no seedling; `CLAUDE.md` "Audio".)
- [ ] Music player: synced stems, bar-line layer changes, loop points, `music.ron`. (Started: `MusicDeck` plays one
      file per cue, looped whole, fades in real time; cues and the lobby rules are in `assets/config/audio.ron`.)
- [ ] **Lobby piece** (section 2): brief a composer, get the 4 stems + intro sting + countdown sting; wire the lobby
      states and messages listed above. (Wired with one local placeholder file: fade in at boot, full in the lobby,
      fade out on `MatchStarting` / leaving the menu, back in on "Main menu"; stems and stings still to do.)
- [ ] Verdant Valley theme (day + night) and three event cues (arrival, dawn / dusk, site powered on).
- [ ] Ambience beds per zone and time of day (doc 09 section 6).
- [ ] Voice: decide the voiced roles, write the first script (lobby announcer + visor AI onboarding), send the
      recording spec + release form to the friend's actors, add `VoiceLineRequested` + subtitles.
- [ ] Sentinel effort sounds (jump, land, hit) recorded and processed through the robot chain.
- [ ] Loudness pass: -24 LUFS integrated over a 30 min play capture (`LoudnessNode`, dev flag).
- [ ] Later regions' themes (section 3 table).
