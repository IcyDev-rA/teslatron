pub mod config;
pub mod custom; // [CUSTOM FEATURES] Isolated custom mutators, Bomb Kick, callouts, taunts & awards
pub mod rng;
pub mod maps;
pub mod entities;
pub mod bot_ai;
pub mod game;
pub mod input;
pub mod nav;

#[cfg(target_arch = "wasm32")]
mod artwork;
#[cfg(target_arch = "wasm32")]
mod profile;
#[cfg(target_arch = "wasm32")]
mod renderer;
#[cfg(target_arch = "wasm32")]
mod sound;
#[cfg(target_arch = "wasm32")]
mod sprites;
#[cfg(target_arch = "wasm32")]
mod ui;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn start() {
    ui::App::mount();
}
