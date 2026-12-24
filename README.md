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
├── styles/teslatron.css    # 1:1 Windows XP Luna Blue window chrome, controls, taskbar & Java Applet CSS
├── assets/                 # Original Ninja Games sprite sheets (GIF + lossless RLE) & logos
├── pkg/                    # Compiled WebAssembly module + wasm-bindgen glue
└── src/
    ├── lib.rs              # Crate root & WASM entry point
    ├── config.rs           # Constants, palettes, spawns, rank ladder, Difficulty
    ├── rng.rs              # Deterministic PRNG
    ├── maps.rs             # MapId & Grid (4 Classic + 4 Modern [CUSTOM] 13×11 maps & map voting)
    ├── custom.rs           # Isolated [CUSTOM FEATURE] mutators, callouts, bot banter & awards
    ├── entities.rs         # Player, Bomb, Explosion, PowerUp, Spark, SeatConfig
    ├── bot_ai.rs           # DangerMap & BotPlanner (4-level tactical BFS AI)
    ├── game.rs             # Game, MatchConfig, SuddenDeathController, ScreenShake & unit tests
    ├── sprites.rs          # SpriteAtlas (RLE decoder, RGB suit recolorer, 3-part face slicer)
    ├── renderer.rs         # ArenaRenderer (2.5D Canvas world, map previews & HUD layers)
    ├── sound.rs            # SoundEngine (Web Audio API retro SFX synthesizer)
    ├── input.rs            # InputState (customizable hotkeys + universal W3C Gamepad API support)
    ├── profile.rs          # UserProfile, ProfileStats & ControlBindings (localStorage persistence)
    ├── artwork.rs          # 1:1 XP Luna caption/taskbar/resize-grip/Java cup SVGs & speaker icons
    └── ui/
        ├── mod.rs          # App controller, RAF loop, gamepad polling, event dispatch & XP window shell
        ├── state.rs        # RoomState, LabDraft & RebindTarget OOP models
        ├── events.rs       # DOM, keyboard, gamepad connect/disconnect & Settings rebind handlers
        ├── screens.rs      # Title, Lobby, Character Lab, Settings & Controls, Manual, Hall of Fame & In-Game views
        ├── wiki.rs         # Internal Teslatron Wiki & Historical Archive (timeline, credits, specs, glitches)
        └── dom.rs          # Canvas fitting & HTML utility helpers
```

## Credits & License

- **Source Code**: Original Rust, HTML, and CSS source code in this repository is licensed under the [MIT License](LICENSE).
- **Original Game & Assets**: **Teslatron** was originally created by **Ninja Games** (Gothenburg, Sweden — Maciek Drejak & Jesper "Duffe" Skoog). The original sprites and artwork under `assets/` are **not** covered by the code license and remain the property of their original creators. This is a non-profit fan restoration and preservation project; if you are a rights holder and would like any original assets removed, please open an issue or contact the repository owner.
