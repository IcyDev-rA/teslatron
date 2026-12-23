# Teslatron

A **100% Rust + WebAssembly** browser restoration of the classic early-2000s Ninja Games arena bomber **Teslatron**.

## Features

- **100% Rust / WebAssembly** (`wasm32-unknown-unknown` + `wasm-bindgen` + `web-sys`) — simulation, AI, sprite decoding, 2.5D Canvas renderer, Web Audio SFX, and Windows XP Applet UI all run in WASM.
- **Classic Java Applet Look**: Exact early-2000s `"Game"` in-game layout (sharp-bordered left roster cards, 13×11 arena, `Enter`-to-chat comic speech bubbles) plus reimagined Title, Lobby, Character Lab, Manual, and Hall of Fame screens.
- **All 4 Classic Maps (13×11)**: `Standard`, `One Passage`, `Walls`, and `Hearts`, with `4:00` or `20:00 Classic` timers and optional Sudden Death.
- **Up to 5 Players**: Solo vs. tactical danger-aware BFS bots (`Classic`, `Smart`, `Ruthless`) with interactive lobby face/suit cycling, or add a **Local Player 2** (`WASD` + `Shift`/`E`).
- **Character Lab**: Mix-and-match 3-part faces (`33 × 33 × 33 = 35,937` combos) and live RGB robot suit paint with animated 4-direction + victory previews.
- **Hall of Fame & Retro Audio**: Arena Rating ladder culminating in **Tesla God**, synthesized Web Audio SFX, impact screen shake, and mid-match pause.

## Controls

| Action | Player 1 (Solo) | Player 1 (2P) | Player 2 (2P) |
| --- | --- | --- | --- |
| Move | `Arrow Keys` or `WASD` | `Arrow Keys` | `W A S D` |
| Plant Bomb | `Space` | `Space` | `Left Shift` / `E` / `Q` |
| Speech Bubble / Pause | `Enter` / `P` or `Esc` | `Enter` / `P` or `Esc` | — |

## Quick Start

Prebuilt WebAssembly output is included in `pkg/`, so you can serve the repo directly with any static file server:

```bash
python3 -m http.server 5173
```

Then open `http://localhost:5173`.

## Build & Test from Source

Requires Rust (`rustup target add wasm32-unknown-unknown`) and `wasm-bindgen-cli`:

```bash
cargo test          # Run native Rust simulation & map tests
./build.sh          # Compile release WASM -> pkg/teslatron_bg.wasm
```

## Project Layout

```text
├── Cargo.toml / build.sh   # Rust crate & WASM release build script
├── index.html              # Minimal WASM loader
├── styles/teslatron.css    # Classic forest-green & cream UI theme
├── assets/                 # Classic sprite sheets (GIF + lossless RLE) & artwork
├── pkg/                    # Compiled WebAssembly module + JS glue
└── src/
    ├── lib.rs              # WASM entry point
    ├── config.rs           # Constants, palettes, spawns, suit & face configs
    ├── maps.rs             # 4 classic 13×11 maps & grid system
    ├── entities.rs         # Player, Bomb, Explosion, PowerUp, Spark
    ├── bot_ai.rs           # Danger-aware BFS bot AI with chain prediction
    ├── game.rs             # 60Hz fixed-timestep simulation + unit tests
    ├── sprites.rs          # Embedded RLE decoder, RGB suit recolorer & face slicer
    ├── renderer.rs         # 2.5D Canvas renderer & mini-map previews
    ├── sound.rs            # Web Audio API retro SFX synthesizer
    ├── input.rs            # Keyboard direction-stack input handler
    ├── profile.rs          # localStorage profile & stats persistence
    └── ui.rs               # Full SPA views, lobby, match HUD & customizer
```

## Credits & License

Originally created by **Ninja Games** (Gothenburg, Sweden — Maciek Drejak & Jesper "Duffe" Skoog). This is a non-profit nostalgia restoration project. Code is released under the [MIT License](LICENSE).
