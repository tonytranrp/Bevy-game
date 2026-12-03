# Design: loading screens and main menu (green valley theme)

Mockups for the single-player front end: boot loading screen, main menu and the
"entering the world" loading screen. Made 2026-12-02.

**Chosen layout: main menu option B (bottom dock).** Option A is kept for reference.

## Folder layout

| Folder | What is in it |
|---|---|
| `images/` | PNG pictures of every screen (1280×720) |
| `screens/` | The same screens as plain HTML pages: open one in a browser to view it. They need `sentinel_cutout.png` next to them and load fonts from Google Fonts |
| `source/` | The original design-canvas files (`*.dc.html` + `canvas.json`). Edit these, not the HTML |

## Screens

| # | Picture | Source file | What it shows |
|---|---|---|---|
| 1 | `images/1_boot_loading.png` | `Loading.dc.html` | Boot: the character appears from the feet up as parts load; progress bar and stage list on the left |
| 2 | `images/2_main_menu_option_A_side.png` | `Main.dc.html` | Main menu, option A: menu card bottom-left |
| 3 | `images/3_entering_the_world.png` | `LobbyReady.dc.html` | After Play: blurred valley, progress bar and the real controls |
| 4 | `images/4_main_menu_option_B_dock_CHOSEN.png` | `LobbyDock.dc.html` | **Main menu, option B (chosen):** small centred title; one frosted bar at the bottom with rotate/zoom hint, Settings, Quit and Play |
| 5 | `images/5_background_valley.png` | `Scene.dc.html` | The background alone: guide for the real 3D scene behind the menu |

## Style

- Colours: leaf green `#a8d672` (Play button, progress), deep forest `#12301b` / `#16301f`,
  cream text `#f6f3e6`, frosted panels `rgba(18, 42, 26, 0.6)` with blur.
- Fonts in the mockups: Cinzel (title), Outfit (everything else).
- In game the character and valley are real 3D (turntable model, scene geometry, lights,
  particles); the mockups use a picture cut from a game screenshot and flat CSS shapes.

## Mockup vs game

- Single player: no ready button, seats or countdown. The hub flow becomes Play → loading → game.
- "Drag to rotate · Scroll to zoom" on the menu is a new feature (not in the game yet).
- The stage names and part counts on the loading screens are examples.
