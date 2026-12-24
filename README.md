# Teslatron

A **100% pure Rust + WebAssembly** browser restoration of the classic early-2000s Ninja Games arena bomber **Teslatron**, styled as an authentic Windows XP / Java Applet window.

## Features

- **100% Rust / WebAssembly** (`wasm32-unknown-unknown` + `wasm-bindgen` + `web-sys`) — simulation, tactical BFS AI, lossless RLE sprite decoding, 2.5D Canvas renderer, Web Audio SFX, and retro Win32/XP Applet UI all run natively in WASM.
- **1:1 Windows XP Luna Blue Applet UI**: Authentic glossy Luna Blue titlebar, radial SVG Minimize/Maximize/Close buttons, Java Applet Coffee Cup icon, sculpted 3-layer frame, dotted resize grip, orange-hover XP Luna controls, green-check checkboxes, bottom Windows XP Taskbar (`start` + live tray clock), and 1:1 `"Game"` in-game layout.
- **8 Arena Maps (13×11) + Lobby Map Voting**: **4 Classic 2002 Maps** (`Standard`, `One Passage`, `Walls`, `Hearts`) + **4 Modern `[CUSTOM]` Maps** (`Crossfire`, `Citadel`, `Volt Spiral`, `Power Vault`), clearly separated in Lobby voting (0 votes picks random; `Pure 2002` restricts random to Classic maps), `4:00` or `20:00 Classic` timers, and Sudden Death with warning banner & klaxon alarm.
- **Faithful Mechanics & Classic Quirks**: 3-heart survival with shrinking HUD heart pop, 4 authentic power-ups (`Bomb`, `Lightning`, `Boot`, `Heart`), seamless 4-direction lightning beams, `Enter`-triggered comic speech bubbles, post-elimination spectator fast-forward (`1× / 2× / 4×`), post-match rating summary, and the classic **half-tile block walk desync glitch** (locally stopped on your screen while other players/bots see you walk past the block until you stop or take damage).
- **Up to 5 Players & 4 Distinct AI Levels**: Solo vs. smooth, step-committed BFS bots with 4 distinct intelligence tiers (`Lv.1 Easy`, `Lv.2 Normal`, `Lv.3 Hard`, `Lv.4 Master` — chain-reaction simulation, cage/trap kills, chain-sniping, high-mobility escapes, and Sudden Death wall dodging) customizable globally or per-bot in the Lobby, or **Local Player 2** (`WASD` / 2nd controller).
- **Universal Controller Support & Custom Hotkeys (`[CUSTOM]`)**: Auto-detects all connected browser gamepads (Xbox, PlayStation, Switch, 8BitDo, generic USB/Bluetooth) with per-controller `Auto / P1 / P2` assignment, analog stick deadzone tuning, and click-to-rebind keyboard & gamepad hotkeys in **Settings & Controls** (saved automatically to `localStorage`).
- **Character Lab & Hall of Fame**: Mix-and-match 3-part faces (`33 × 33 × 33 = 35,937` combos), live RGB suit paint with animated robot previews, and an Arena Rating ladder culminating in **Tesla God**.
- **Optional Custom Rules (`src/custom.rs`, marked `[CUSTOM]`)**: Toggleable Lobby mutators (*Bomb Kick*, *2× Hyper Loot*, *Mega Start*, *Arcade Callouts / Bot Banter / Quick Taunts `1–4` / Post-Match Awards*) or one-click **Pure 2002** mode.

## Controls (Default — Fully Remappable in Settings)

| Action | Player 1 (Solo) | Player 1 (2P) | Player 2 (2P) | Gamepad (Default) |
| --- | --- | --- | --- | --- |
| Move | `Arrow Keys` or `WASD` | `Arrow Keys` | `W A S D` | `Left Stick` / `D-Pad` |
| Plant Bomb | `Space` | `Space` | `Left Shift` / `E` / `Q` | `A / Cross` or `X / Square` |
| Chat / Taunts / Pause / Mute | `Enter` / `1–4` / `P` or `Esc` / `M` | `Enter` / `1–4` / `P` or `Esc` / `M` | — | `Y / Triangle` (Taunt) / `Start` (Pause) |

## Quick Start

Prebuilt WebAssembly output is included in `pkg/`, so you can serve the repo directly with any static file server:

```bash
python3 -m http.server 5173
```

Then open `http://localhost:5173`.

## Build & Test from Source

Requires Rust (`rustup target add wasm32-unknown-unknown`) and `wasm-bindgen-cli`:

```bash
cargo test                                              # Run native Rust simulation & map tests
cargo clippy --all-targets -- -D warnings               # Strict native lint check
cargo clippy --target wasm32-unknown-unknown -- -D warnings # Strict WASM lint check
./build.sh                                              # Compile release WASM -> pkg/teslatron_bg.wasm
```

## Project Layout

```text
├── Cargo.toml / build.sh   # Rust crate & WASM release build script
├── index.html              # Minimal WASM loader
├── styles/teslatron.css    # Early-2000s Windows XP / Java AWT Applet stylesheet
├── assets/sprites/         # Original sprite sheets (GIF + lossless RLE)
├── pkg/                    # Compiled WebAssembly module + wasm-bindgen glue
└── src/
    ├── lib.rs              # Crate root & WASM entry point
    ├── config.rs           # Constants, palettes, spawns, rank ladder, Difficulty
    ├── rng.rs              # Deterministic PRNG
    ├── maps.rs             # MapId & Grid (4 classic 13×11 maps)
    ├── entities.rs         # Player, Bomb, Explosion, PowerUp, Spark, SeatConfig
    ├── bot_ai.rs           # DangerMap & BotPlanner (tactical BFS AI)
    ├── game.rs             # Game, MatchConfig, SuddenDeathController, ScreenShake & unit tests
    ├── sprites.rs          # SpriteAtlas (RLE decoder, RGB suit recolorer, 3-part face slicer)
    ├── renderer.rs         # ArenaRenderer (2.5D Canvas world & HUD layers)
    ├── sound.rs            # SoundEngine (Web Audio API retro SFX synthesizer)
    ├── input.rs            # InputState (direction-stack keyboard handler)
    ├── profile.rs          # UserProfile & ProfileStats (localStorage persistence)
    ├── artwork.rs          # Titlebar robot icon & speaker SVG helpers
    └── ui/
        ├── mod.rs          # App controller, RAF loop, event dispatch & XP window chrome
        ├── state.rs        # RoomState & LabDraft OOP models
        ├── events.rs       # DOM event listeners, keyboard & click handlers
        ├── screens.rs      # Title, Lobby, Character Lab, Manual, Hall of Fame & In-Game views
        └── dom.rs          # Canvas fitting & HTML utility helpers
```

## Credits & License

Originally created by **Ninja Games** (Gothenburg, Sweden — Maciek Drejak & Jesper "Duffe" Skoog). This is a non-profit nostalgia restoration project. Code is released under the [MIT License](LICENSE).
