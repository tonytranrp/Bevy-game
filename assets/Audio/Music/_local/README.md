# Local-only music (never committed)

Everything in this folder except this README is git-ignored, because the repository is **public**: a commercial
track pushed here would be published to everyone.

Put the lobby track here as a file you bought (lossless FLAC or WAV, 44.1/48 kHz), named:

- `lobby.flac` (or `lobby.wav` / `lobby.ogg`)

Reference picked 2026-12-09 for the lobby: Nils Frahm, "My Friend the Forest" (close-mic'd felt piano, gentle
swaying rhythm) and "Sunson" (reed/flute textures, soft synth pulse over a low drone). Plan and the brief for an
original replacement piece: `Design/Audio/01_music_and_voice_plan.md`.

The game does not play audio yet (`sdk/audio` is a stub; `bevy_seedling` is planned), so the file is only picked up
once the music player from the plan is built.
