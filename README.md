# Teslatron

A **100% Rust + WebAssembly** browser restoration of the early-2000s Ninja Games arena bomber **Teslatron**, presented in a Windows XP Luna Blue Java Applet window.

## Highlights

- **Classic 2002 Core**: 13×11 tile-rail arena, 4 original maps (`Standard`, `One Passage`, `Walls`, `Hearts`), 3-heart survival with electric zap stun-lock (repeat blasts hit again and reset stun), 4 power-ups (`Bomb`, `Lightning`, `Boot`, `Heart`), chain-detonating beams, `Enter` speech bubbles, `20:00` / `4:00` timers, dynamically paced Sudden Death, and the precise half-tile block walk glitch.
- **Custom Additions (`[CUSTOM]`)**: 4 symmetrical modern arenas (`Crossfire`, `Citadel`, `Volt Spiral`, `Power Vault`), Lobby map voting, 4-tier tactical BFS bots (`Lv.1 Easy`–`Lv.4 Master`), Local 2P, optional mutators (*Bomb Kick*, *2× Loot*, *Mega Start*, *Callouts* — or one-click **Pure 2002**), optional Screen Shake (OFF by default), universal browser Gamepad support + remappable hotkeys, Mouse4/Mouse5 Back/Forward navigation in a fixed-size XP window, live Title Hall of Fame ladder (up to **Tesla God**), Character Lab (`35,937` face combos + RGB suit & face glass paint), and an internal 6-chapter Teslatron Wiki.

## Default Controls *(Remappable in Settings)*

| Action | P1 (Solo) | P1 / P2 (2P) | Gamepad |
| --- | --- | --- | --- |
| Move | `Arrows` / `WASD` | `Arrows` / `WASD` | `Left Stick` / `D-Pad` |
| Bomb | `Space` | `Space` / `Shift` (`E`/`Q`) | `A` / `X` |
| Chat / Taunts / Pause / Mute | `Enter` / `1–4` / `P` (`Esc`) / `M` | `Enter` / `1–4` / `P` / `M` | `Y` (Taunt) / `Start` (Pause) |
| Navigate Screens | `Mouse4` / `Mouse5` / `Esc` | `Mouse4` / `Mouse5` / `Esc` | — |

## Quick Start

Prebuilt WebAssembly is committed in `pkg/`. Launch a local server and open the game in your browser:

- **Windows**: double-click `launch.bat` (or run `.\launch.bat`)
- **Linux / macOS**: run `./launch.sh`

*(Pass an optional port as an argument, e.g. `./launch.sh 8080` or `.\launch.bat 8080`; defaults to `5173`.)*

## Build & Test

Requires Rust (`rustup target add wasm32-unknown-unknown`) and `wasm-bindgen-cli` (`cargo install wasm-bindgen-cli --version 0.2.130 --locked`):

- **Windows**: double-click `build.bat` (or run `.\build.bat`)
- **Linux / macOS**: run `./build.sh`

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings
```

## Layout

- `src/` — Engine (`game.rs`, `maps.rs`, `entities.rs`, `bot_ai.rs`, `custom.rs`, `nav.rs`), rendering/audio/input (`sprites.rs`, `renderer.rs`, `sound.rs`, `input.rs`, `artwork.rs`, `profile.rs`), and XP UI (`ui/`).
- `styles/teslatron.css` & `index.html` — Windows XP Luna Blue window chrome, taskbar, and WASM loader.
- `build.sh` / `build.bat` & `launch.sh` / `launch.bat` — Cross-platform build and local server launchers.
- `assets/` — Embedded lossless sprite sheets (`graphics.rle`, `faces.rle`) and classic Ninja Games logos.
- `pkg/` — Prebuilt `teslatron_bg.wasm` + JS glue.

## Credits & License

- **Code**: Licensed under the [MIT License](LICENSE).
- **Original Game & Assets**: Created by **Ninja Games** (Gothenburg, Sweden — Maciek Drejak & Jesper "Duffe" Skoog). Original sprites and logos under `assets/` are **not** covered by the MIT License and remain the property of their original creators. Non-profit preservation project; rights holders may open an issue to request removal.
