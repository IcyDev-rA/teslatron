use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::config::Direction;
use crate::game::PlayerInputState;

// ============================================================================
// [CUSTOM FEATURE] CUSTOMIZABLE KEYBOARD HOTKEYS & UNIVERSAL GAMEPAD BINDINGS
// ============================================================================

/// [CUSTOM FEATURE] Player movement & bomb keyboard bindings (stored as DOM `KeyboardEvent.code`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerKeyBindings {
    pub up: String,
    pub down: String,
    pub left: String,
    pub right: String,
    pub bomb: String,
}

impl Default for PlayerKeyBindings {
    fn default() -> Self {
        Self::p1_default()
    }
}

impl PlayerKeyBindings {
    pub fn p1_default() -> Self {
        Self {
            up: "ArrowUp".into(),
            down: "ArrowDown".into(),
            left: "ArrowLeft".into(),
            right: "ArrowRight".into(),
            bomb: "Space".into(),
        }
    }

    pub fn p2_default() -> Self {
        Self {
            up: "KeyW".into(),
            down: "KeyS".into(),
            left: "KeyA".into(),
            right: "KeyD".into(),
            bomb: "ShiftLeft".into(),
        }
    }

    pub fn direction_for(&self, code: &str) -> Option<Direction> {
        if code == self.up {
            Some(Direction::Up)
        } else if code == self.down {
            Some(Direction::Down)
        } else if code == self.left {
            Some(Direction::Left)
        } else if code == self.right {
            Some(Direction::Right)
        } else {
            None
        }
    }
}

/// [CUSTOM FEATURE] Universal gamepad button/stick bindings & per-player controller assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadBindings {
    pub bomb_btn: u16,
    pub alt_bomb_btn: u16,
    pub pause_btn: u16,
    pub taunt_btn: u16,
    pub dpad_up: u16,
    pub dpad_down: u16,
    pub dpad_left: u16,
    pub dpad_right: u16,
    pub use_left_stick: bool,
    /// Stick deadzone percentage (`15..=60`, default `30` = 0.30).
    pub deadzone_pct: u8,
    /// Optional explicit browser gamepad index for Player 1 (`None` = Auto / Any connected).
    pub p1_pad: Option<u32>,
    /// Optional explicit browser gamepad index for Player 2 (`None` = Auto / 2nd connected).
    pub p2_pad: Option<u32>,
}

impl Default for GamepadBindings {
    fn default() -> Self {
        Self {
            bomb_btn: 0,     // A / Cross / B (Nintendo)
            alt_bomb_btn: 2, // X / Square
            pause_btn: 9,    // Start / Options / +
            taunt_btn: 3,    // Y / Triangle
            dpad_up: 12,
            dpad_down: 13,
            dpad_left: 14,
            dpad_right: 15,
            use_left_stick: true,
            deadzone_pct: 30,
            p1_pad: None,
            p2_pad: None,
        }
    }
}

impl GamepadBindings {
    pub fn deadzone(&self) -> f64 {
        (self.deadzone_pct.clamp(15, 60) as f64) / 100.0
    }
}

/// [CUSTOM FEATURE] Full user-customizable keyboard & gamepad control configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlBindings {
    pub p1: PlayerKeyBindings,
    pub p2: PlayerKeyBindings,
    pub chat: String,
    pub pause: String,
    pub mute: String,
    pub taunts: [String; 4],
    pub gamepad: GamepadBindings,
}

impl Default for ControlBindings {
    fn default() -> Self {
        Self {
            p1: PlayerKeyBindings::p1_default(),
            p2: PlayerKeyBindings::p2_default(),
            chat: "Enter".into(),
            pause: "KeyP".into(),
            mute: "KeyM".into(),
            taunts: [
                "Digit1".into(),
                "Digit2".into(),
                "Digit3".into(),
                "Digit4".into(),
            ],
            gamepad: GamepadBindings::default(),
        }
    }
}

impl ControlBindings {
    pub fn is_movement_or_bomb_key(&self, code: &str) -> bool {
        self.p1.direction_for(code).is_some()
            || self.p2.direction_for(code).is_some()
            || code == self.p1.bomb
            || code == self.p2.bomb
            || matches!(code, "KeyE" | "KeyQ")
    }

    pub fn taunt_index_for_key(&self, code: &str) -> Option<usize> {
        self.taunts.iter().position(|k| k == code)
    }

    pub fn get_key_binding(&self, slot: &str) -> Option<&str> {
        match slot {
            "p1_up" => Some(&self.p1.up),
            "p1_down" => Some(&self.p1.down),
            "p1_left" => Some(&self.p1.left),
            "p1_right" => Some(&self.p1.right),
            "p1_bomb" => Some(&self.p1.bomb),
            "p2_up" => Some(&self.p2.up),
            "p2_down" => Some(&self.p2.down),
            "p2_left" => Some(&self.p2.left),
            "p2_right" => Some(&self.p2.right),
            "p2_bomb" => Some(&self.p2.bomb),
            "chat" => Some(&self.chat),
            "pause" => Some(&self.pause),
            "mute" => Some(&self.mute),
            "taunt_0" => Some(&self.taunts[0]),
            "taunt_1" => Some(&self.taunts[1]),
            "taunt_2" => Some(&self.taunts[2]),
            "taunt_3" => Some(&self.taunts[3]),
            _ => None,
        }
    }

    pub fn set_key_binding(&mut self, slot: &str, code: String) -> bool {
        match slot {
            "p1_up" => self.p1.up = code,
            "p1_down" => self.p1.down = code,
            "p1_left" => self.p1.left = code,
            "p1_right" => self.p1.right = code,
            "p1_bomb" => self.p1.bomb = code,
            "p2_up" => self.p2.up = code,
            "p2_down" => self.p2.down = code,
            "p2_left" => self.p2.left = code,
            "p2_right" => self.p2.right = code,
            "p2_bomb" => self.p2.bomb = code,
            "chat" => self.chat = code,
            "pause" => self.pause = code,
            "mute" => self.mute = code,
            "taunt_0" => self.taunts[0] = code,
            "taunt_1" => self.taunts[1] = code,
            "taunt_2" => self.taunts[2] = code,
            "taunt_3" => self.taunts[3] = code,
            _ => return false,
        }
        true
    }

    pub fn set_gamepad_button(&mut self, slot: &str, button_idx: u16) -> bool {
        match slot {
            "gp_bomb" => self.gamepad.bomb_btn = button_idx,
            "gp_alt_bomb" => self.gamepad.alt_bomb_btn = button_idx,
            "gp_pause" => self.gamepad.pause_btn = button_idx,
            "gp_taunt" => self.gamepad.taunt_btn = button_idx,
            "gp_up" => self.gamepad.dpad_up = button_idx,
            "gp_down" => self.gamepad.dpad_down = button_idx,
            "gp_left" => self.gamepad.dpad_left = button_idx,
            "gp_right" => self.gamepad.dpad_right = button_idx,
            _ => return false,
        }
        true
    }
}

/// [CUSTOM FEATURE] Platform-independent snapshot of one connected browser Gamepad.
#[derive(Debug, Clone, PartialEq)]
pub struct GamepadSnapshot {
    pub index: u32,
    pub id: String,
    pub mapping: String,
    pub buttons_pressed: Vec<bool>,
    pub axes: Vec<f64>,
}

impl GamepadSnapshot {
    pub fn short_name(&self) -> String {
        let trimmed = self.id.trim();
        if trimmed.is_empty() {
            return format!("Controller #{}", self.index + 1);
        }
        // Strip verbose "(STANDARD GAMEPAD Vendor: ...)" suffixes for readable UI display
        let base = trimmed.split('(').next().unwrap_or(trimmed).trim();
        let display = if base.is_empty() { trimmed } else { base };
        if display.chars().count() > 34 {
            let cut: String = display.chars().take(31).collect();
            format!("{cut}...")
        } else {
            display.to_string()
        }
    }

    pub fn button_down(&self, idx: u16) -> bool {
        self.buttons_pressed
            .get(idx as usize)
            .copied()
            .unwrap_or(false)
    }

    pub fn active_buttons(&self) -> Vec<u16> {
        self.buttons_pressed
            .iter()
            .enumerate()
            .filter_map(|(i, &down)| if down { Some(i as u16) } else { None })
            .collect()
    }

    /// Reads 4-way movement direction from D-Pad buttons, left analog stick, and generic HAT axes.
    pub fn direction(&self, cfg: &GamepadBindings) -> Option<Direction> {
        if self.button_down(cfg.dpad_up) {
            return Some(Direction::Up);
        }
        if self.button_down(cfg.dpad_down) {
            return Some(Direction::Down);
        }
        if self.button_down(cfg.dpad_left) {
            return Some(Direction::Left);
        }
        if self.button_down(cfg.dpad_right) {
            return Some(Direction::Right);
        }

        let dz = cfg.deadzone();

        // Standard left analog stick (axes 0 = X, 1 = Y)
        if cfg.use_left_stick && self.axes.len() >= 2 {
            let ax = self.axes[0];
            let ay = self.axes[1];
            if let Some(dir) = dominant_axis_dir(ax, ay, dz) {
                return Some(dir);
            }
        }

        // Generic / non-standard HID controllers sometimes expose D-pad on axes 6/7
        if self.mapping != "standard" && self.axes.len() >= 8 {
            if let Some(dir) = dominant_axis_dir(self.axes[6], self.axes[7], 0.5) {
                return Some(dir);
            }
        }

        None
    }
}

fn dominant_axis_dir(ax: f64, ay: f64, dz: f64) -> Option<Direction> {
    let abs_x = ax.abs();
    let abs_y = ay.abs();
    if abs_x < dz && abs_y < dz {
        return None;
    }
    if abs_x >= abs_y {
        if ax < 0.0 {
            Some(Direction::Left)
        } else {
            Some(Direction::Right)
        }
    } else if ay < 0.0 {
        Some(Direction::Up)
    } else {
        Some(Direction::Down)
    }
}

/// [CUSTOM FEATURE] Edge-triggered events emitted from polling all connected gamepads each frame.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GamepadFrameEvents {
    pub pause_pressed: bool,
    pub taunt_pressed: bool,
    pub captured_button: Option<(u32, u16)>,
    pub connected_changed: bool,
}

/// Direction-stack keyboard + universal gamepad input controller supporting customizable
/// hotkeys, equal-priority Arrows+WASD in solo mode, split P1/P2 in local 2P mode,
/// and all connected browser controllers.
pub struct InputState {
    pub bindings: ControlBindings,
    keys: HashSet<String>,
    just_pressed: HashSet<String>,
    /// Unified most-recent direction stack for solo play (P1 Primary + P1 Alt share equal priority).
    solo_dir_stack: Vec<Direction>,
    p1_dir_stack: Vec<Direction>,
    p2_dir_stack: Vec<Direction>,
    pub local_two_player: bool,

    // [CUSTOM FEATURE] Live connected gamepads & per-player gamepad state
    pub connected_pads: Vec<GamepadSnapshot>,
    prev_pad_buttons: HashMap<u32, Vec<bool>>,
    pad_move_dir: [Option<Direction>; 2],
    pad_bomb_just_pressed: [bool; 2],
}

impl Default for InputState {
    fn default() -> Self {
        Self::with_bindings(ControlBindings::default())
    }
}

impl InputState {
    pub fn with_bindings(bindings: ControlBindings) -> Self {
        Self {
            bindings,
            keys: HashSet::new(),
            just_pressed: HashSet::new(),
            solo_dir_stack: Vec::new(),
            p1_dir_stack: Vec::new(),
            p2_dir_stack: Vec::new(),
            local_two_player: false,
            connected_pads: Vec::new(),
            prev_pad_buttons: HashMap::new(),
            pad_move_dir: [None, None],
            pad_bomb_just_pressed: [false, false],
        }
    }

    pub fn set_bindings(&mut self, bindings: ControlBindings) {
        self.bindings = bindings;
        self.clear();
    }

    pub fn on_key_down(&mut self, code: &str) {
        if !self.keys.contains(code) {
            self.just_pressed.insert(code.to_string());
            if let Some(d) = self.bindings.p1.direction_for(code) {
                self.p1_dir_stack.retain(|&x| x != d);
                self.p1_dir_stack.push(d);
                self.solo_dir_stack.retain(|&x| x != d);
                self.solo_dir_stack.push(d);
            }
            if let Some(d) = self.bindings.p2.direction_for(code) {
                self.p2_dir_stack.retain(|&x| x != d);
                self.p2_dir_stack.push(d);
                self.solo_dir_stack.retain(|&x| x != d);
                self.solo_dir_stack.push(d);
            }
        }
        self.keys.insert(code.to_string());
    }

    pub fn on_key_up(&mut self, code: &str) {
        self.keys.remove(code);
        if let Some(d) = self.bindings.p1.direction_for(code) {
            self.p1_dir_stack.retain(|&x| x != d);
            if !self.p2_dir_stack.contains(&d) {
                self.solo_dir_stack.retain(|&x| x != d);
            }
        }
        if let Some(d) = self.bindings.p2.direction_for(code) {
            self.p2_dir_stack.retain(|&x| x != d);
            if !self.p1_dir_stack.contains(&d) {
                self.solo_dir_stack.retain(|&x| x != d);
            }
        }
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.just_pressed.clear();
        self.solo_dir_stack.clear();
        self.p1_dir_stack.clear();
        self.p2_dir_stack.clear();
        self.pad_move_dir = [None, None];
        self.pad_bomb_just_pressed = [false, false];
    }

    /// [CUSTOM FEATURE] Polls a frame's connected gamepad snapshots, updating movement,
    /// rising-edge bomb/pause/taunt inputs, and button-capture events across all pads.
    pub fn poll_gamepads(&mut self, snapshots: &[GamepadSnapshot]) -> GamepadFrameEvents {
        let mut events = GamepadFrameEvents::default();

        let prev_ids: Vec<(u32, &str)> = self
            .connected_pads
            .iter()
            .map(|p| (p.index, p.id.as_str()))
            .collect();
        let next_ids: Vec<(u32, &str)> = snapshots
            .iter()
            .map(|p| (p.index, p.id.as_str()))
            .collect();
        events.connected_changed = prev_ids != next_ids;

        // Compute rising-edge button presses per pad
        let mut newly_pressed_by_pad: HashMap<u32, Vec<u16>> = HashMap::new();
        for pad in snapshots {
            let prev = self.prev_pad_buttons.get(&pad.index);
            let mut edges = Vec::new();
            for (btn_i, &down) in pad.buttons_pressed.iter().enumerate() {
                let was_down = prev.and_then(|v| v.get(btn_i)).copied().unwrap_or(false);
                if down && !was_down {
                    let b = btn_i as u16;
                    edges.push(b);
                    if events.captured_button.is_none() {
                        events.captured_button = Some((pad.index, b));
                    }
                }
            }
            newly_pressed_by_pad.insert(pad.index, edges);
        }

        // Update stored previous button states (drop disconnected pad indices)
        let active_indices: HashSet<u32> = snapshots.iter().map(|p| p.index).collect();
        self.prev_pad_buttons
            .retain(|idx, _| active_indices.contains(idx));
        for pad in snapshots {
            self.prev_pad_buttons
                .insert(pad.index, pad.buttons_pressed.clone());
        }
        self.connected_pads = snapshots.to_vec();

        let gp = &self.bindings.gamepad;
        self.pad_move_dir = [None, None];

        // Resolve which connected pads drive Player 1 and Player 2
        let p1_pads = self.resolve_player_pads(0, snapshots);
        let p2_pads = if self.local_two_player {
            self.resolve_player_pads(1, snapshots)
        } else {
            Vec::new()
        };

        for pad in &p1_pads {
            if self.pad_move_dir[0].is_none() {
                self.pad_move_dir[0] = pad.direction(gp);
            }
            if let Some(edges) = newly_pressed_by_pad.get(&pad.index) {
                if edges.contains(&gp.bomb_btn) || edges.contains(&gp.alt_bomb_btn) {
                    self.pad_bomb_just_pressed[0] = true;
                }
                if edges.contains(&gp.pause_btn) {
                    events.pause_pressed = true;
                }
                if edges.contains(&gp.taunt_btn) {
                    events.taunt_pressed = true;
                }
            }
        }

        for pad in &p2_pads {
            if self.pad_move_dir[1].is_none() {
                self.pad_move_dir[1] = pad.direction(gp);
            }
            if let Some(edges) = newly_pressed_by_pad.get(&pad.index) {
                if edges.contains(&gp.bomb_btn) || edges.contains(&gp.alt_bomb_btn) {
                    self.pad_bomb_just_pressed[1] = true;
                }
                if edges.contains(&gp.pause_btn) {
                    events.pause_pressed = true;
                }
            }
        }

        events
    }

    /// Resolves which connected gamepads control `player_index` (`0` = P1, `1` = P2).
    /// - If the user explicitly assigned a pad index in Settings, only that pad drives the player.
    /// - In solo mode with `p1_pad = None`, **any** connected controller drives Player 1 seamlessly!
    /// - In local 2P mode with Auto assignment, the 1st connected pad drives P1 and the 2nd drives P2.
    fn resolve_player_pads<'a>(
        &self,
        player_index: u8,
        snapshots: &'a [GamepadSnapshot],
    ) -> Vec<&'a GamepadSnapshot> {
        let gp = &self.bindings.gamepad;
        if player_index == 0 {
            if let Some(target_idx) = gp.p1_pad {
                return snapshots
                    .iter()
                    .filter(|p| p.index == target_idx)
                    .collect();
            }
            if !self.local_two_player {
                // Solo play: all connected controllers work immediately!
                return snapshots.iter().collect();
            }
            // 2P Auto: first connected pad not explicitly pinned to P2
            return snapshots
                .iter()
                .find(|p| gp.p2_pad != Some(p.index))
                .into_iter()
                .collect();
        }

        if let Some(target_idx) = gp.p2_pad {
            return snapshots
                .iter()
                .filter(|p| p.index == target_idx)
                .collect();
        }
        // 2P Auto: first connected pad not driving P1
        let p1_claimed = gp.p1_pad.or_else(|| snapshots.first().map(|p| p.index));
        snapshots
            .iter()
            .find(|p| Some(p.index) != p1_claimed)
            .into_iter()
            .collect()
    }

    pub fn consume_player_input(&mut self, player_index: u8) -> PlayerInputState {
        if player_index == 0 {
            let kb_dir = if self.local_two_player {
                self.p1_dir_stack.last().copied()
            } else {
                self.solo_dir_stack.last().copied()
            };
            let move_dir = kb_dir.or(self.pad_move_dir[0]);
            let mut bomb = self.just_pressed.remove(&self.bindings.p1.bomb);
            if !self.local_two_player {
                bomb |= self.just_pressed.remove(&self.bindings.p2.bomb);
                bomb |= self.just_pressed.remove("KeyE");
            }
            if self.pad_bomb_just_pressed[0] {
                bomb = true;
                self.pad_bomb_just_pressed[0] = false;
            }
            PlayerInputState {
                move_dir,
                plant_bomb: bomb,
            }
        } else {
            let kb_dir = self.p2_dir_stack.last().copied();
            let move_dir = kb_dir.or(self.pad_move_dir[1]);
            let mut bomb = self.just_pressed.remove(&self.bindings.p2.bomb)
                | self.just_pressed.remove("KeyE")
                | self.just_pressed.remove("KeyQ");
            if self.pad_bomb_just_pressed[1] {
                bomb = true;
                self.pad_bomb_just_pressed[1] = false;
            }
            PlayerInputState {
                move_dir,
                plant_bomb: bomb,
            }
        }
    }

    pub fn end_frame(&mut self) {
        self.just_pressed.clear();
        self.pad_bomb_just_pressed = [false, false];
    }
}

/// [CUSTOM FEATURE] Polls every connected browser Gamepad via `navigator.getGamepads()`.
#[cfg(target_arch = "wasm32")]
pub fn poll_browser_gamepads(window: &web_sys::Window) -> Vec<GamepadSnapshot> {
    use wasm_bindgen::JsCast;

    let Ok(list) = window.navigator().get_gamepads() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let len = list.length();
    for i in 0..len {
        let val = list.get(i);
        if val.is_null() || val.is_undefined() {
            continue;
        }
        let Ok(pad) = val.dyn_into::<web_sys::Gamepad>() else {
            continue;
        };
        if !pad.connected() {
            continue;
        }
        let btn_arr = pad.buttons();
        let mut buttons_pressed = Vec::with_capacity(btn_arr.length() as usize);
        for b_i in 0..btn_arr.length() {
            let b_val = btn_arr.get(b_i);
            let pressed = b_val
                .dyn_into::<web_sys::GamepadButton>()
                .map(|b| b.pressed() || b.value() > 0.5)
                .unwrap_or(false);
            buttons_pressed.push(pressed);
        }
        let axes_arr = pad.axes();
        let mut axes = Vec::with_capacity(axes_arr.length() as usize);
        for a_i in 0..axes_arr.length() {
            axes.push(axes_arr.get(a_i).as_f64().unwrap_or(0.0));
        }
        out.push(GamepadSnapshot {
            index: pad.index(),
            id: pad.id(),
            mapping: format!("{:?}", pad.mapping()).to_lowercase(),
            buttons_pressed,
            axes,
        });
    }
    out
}

/// [CUSTOM FEATURE] Formats a DOM `KeyboardEvent.code` into a crisp retro keycap label.
pub fn format_key_code(code: &str) -> String {
    match code {
        "ArrowUp" => "↑ Up".into(),
        "ArrowDown" => "↓ Down".into(),
        "ArrowLeft" => "← Left".into(),
        "ArrowRight" => "→ Right".into(),
        "Space" => "Space".into(),
        "Enter" => "Enter".into(),
        "NumpadEnter" => "Num Enter".into(),
        "ShiftLeft" => "L-Shift".into(),
        "ShiftRight" => "R-Shift".into(),
        "ControlLeft" => "L-Ctrl".into(),
        "ControlRight" => "R-Ctrl".into(),
        "AltLeft" => "L-Alt".into(),
        "AltRight" => "R-Alt".into(),
        "Tab" => "Tab".into(),
        "Backspace" => "Backspace".into(),
        "Slash" => "/".into(),
        "Period" => ".".into(),
        "Comma" => ",".into(),
        "Semicolon" => ";".into(),
        "Quote" => "'".into(),
        "BracketLeft" => "[".into(),
        "BracketRight" => "]".into(),
        "Backslash" => "\\".into(),
        "Minus" => "-".into(),
        "Equal" => "=".into(),
        "Backquote" => "`".into(),
        _ if code.starts_with("Key") && code.len() == 4 => code[3..].to_string(),
        _ if code.starts_with("Digit") && code.len() == 6 => code[5..].to_string(),
        _ if code.starts_with("Numpad") => format!("Num {}", &code[6..]),
        _ => code.to_string(),
    }
}

/// [CUSTOM FEATURE] Formats a standard W3C Gamepad button index with Xbox/PS friendly hints.
pub fn format_gamepad_button(btn: u16) -> String {
    match btn {
        0 => "Btn 0 (A / ×)".into(),
        1 => "Btn 1 (B / ○)".into(),
        2 => "Btn 2 (X / □)".into(),
        3 => "Btn 3 (Y / △)".into(),
        4 => "Btn 4 (LB / L1)".into(),
        5 => "Btn 5 (RB / R1)".into(),
        6 => "Btn 6 (LT / L2)".into(),
        7 => "Btn 7 (RT / R2)".into(),
        8 => "Btn 8 (Back / Share)".into(),
        9 => "Btn 9 (Start / Opt)".into(),
        10 => "Btn 10 (L-Stick)".into(),
        11 => "Btn 11 (R-Stick)".into(),
        12 => "Btn 12 (D-Up)".into(),
        13 => "Btn 13 (D-Down)".into(),
        14 => "Btn 14 (D-Left)".into(),
        15 => "Btn 15 (D-Right)".into(),
        16 => "Btn 16 (Home)".into(),
        other => format!("Btn {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pad(index: u32, id: &str, pressed: &[u16], axes: &[f64]) -> GamepadSnapshot {
        let mut buttons_pressed = vec![false; 17];
        for &b in pressed {
            if let Some(slot) = buttons_pressed.get_mut(b as usize) {
                *slot = true;
            }
        }
        GamepadSnapshot {
            index,
            id: id.into(),
            mapping: "standard".into(),
            buttons_pressed,
            axes: axes.to_vec(),
        }
    }

    #[test]
    fn solo_mode_supports_wasd_and_arrows_with_equal_recency_priority() {
        let mut inp = InputState::default();
        inp.on_key_down("KeyD");
        assert_eq!(inp.consume_player_input(0).move_dir, Some(Direction::Right));

        // Pressing ArrowUp while holding D switches immediately to Up; releasing ArrowUp returns to D (Right)
        inp.on_key_down("ArrowUp");
        assert_eq!(inp.consume_player_input(0).move_dir, Some(Direction::Up));
        inp.on_key_up("ArrowUp");
        assert_eq!(inp.consume_player_input(0).move_dir, Some(Direction::Right));

        // Pressing W while holding ArrowDown switches immediately to Up (equal priority!)
        inp.clear();
        inp.on_key_down("ArrowDown");
        inp.on_key_down("KeyW");
        assert_eq!(inp.consume_player_input(0).move_dir, Some(Direction::Up));
        inp.on_key_up("KeyW");
        assert_eq!(inp.consume_player_input(0).move_dir, Some(Direction::Down));
    }

    #[test]
    fn local_two_player_splits_arrows_and_wasd_cleanly() {
        let mut inp = InputState {
            local_two_player: true,
            ..InputState::default()
        };
        inp.on_key_down("KeyW");
        inp.on_key_down("ArrowRight");

        assert_eq!(inp.consume_player_input(0).move_dir, Some(Direction::Right));
        assert_eq!(inp.consume_player_input(1).move_dir, Some(Direction::Up));
    }

    #[test]
    fn custom_hotkey_remapping_controls_movement_and_bomb() {
        let mut bindings = ControlBindings::default();
        assert!(bindings.set_key_binding("p1_up", "KeyI".into()));
        assert!(bindings.set_key_binding("p1_bomb", "KeyJ".into()));

        let mut inp = InputState::with_bindings(bindings);
        inp.on_key_down("KeyI");
        inp.on_key_down("KeyJ");
        let p1 = inp.consume_player_input(0);
        assert_eq!(p1.move_dir, Some(Direction::Up));
        assert!(p1.plant_bomb);

        // Old ArrowUp no longer moves P1 once rebound
        inp.clear();
        inp.on_key_down("ArrowUp");
        assert_eq!(inp.consume_player_input(0).move_dir, None);
    }

    #[test]
    fn universal_gamepad_supports_stick_deadzone_dpad_and_rising_edge_buttons() {
        let mut inp = InputState::default();

        // Slight stick drift below 30% deadzone is ignored
        let drift_pad = make_pad(0, "Xbox Wireless Controller", &[], &[0.18, -0.12]);
        let ev1 = inp.poll_gamepads(&[drift_pad]);
        assert!(ev1.connected_changed);
        assert_eq!(inp.consume_player_input(0).move_dir, None);

        // Pushing left stick right + pressing A (Btn 0) plants bomb once on rising edge
        let active_pad = make_pad(0, "Xbox Wireless Controller", &[0], &[0.85, 0.10]);
        let ev2 = inp.poll_gamepads(std::slice::from_ref(&active_pad));
        assert!(!ev2.connected_changed);
        assert_eq!(ev2.captured_button, Some((0, 0)));
        let p1 = inp.consume_player_input(0);
        assert_eq!(p1.move_dir, Some(Direction::Right));
        assert!(p1.plant_bomb);

        // Holding A on the next frame does NOT re-trigger bomb plant
        inp.poll_gamepads(&[active_pad]);
        let p1_held = inp.consume_player_input(0);
        assert_eq!(p1_held.move_dir, Some(Direction::Right));
        assert!(!p1_held.plant_bomb);

        // Pressing Start (Btn 9) and Y (Btn 3) emit pause + taunt events
        let pause_taunt_pad = make_pad(0, "Xbox Wireless Controller", &[3, 9, 12], &[0.0, 0.0]);
        let ev3 = inp.poll_gamepads(&[pause_taunt_pad]);
        assert!(ev3.pause_pressed);
        assert!(ev3.taunt_pressed);
        assert_eq!(inp.consume_player_input(0).move_dir, Some(Direction::Up));
    }

    #[test]
    fn multi_controller_auto_routes_to_p1_and_p2_and_honors_explicit_assignment() {
        let mut inp = InputState {
            local_two_player: true,
            ..InputState::default()
        };

        let pad0 = make_pad(0, "DualSense Wireless Controller", &[14], &[0.0, 0.0]);
        let pad1 = make_pad(1, "Nintendo Switch Pro Controller", &[0], &[0.0, 0.9]);
        inp.poll_gamepads(&[pad0.clone(), pad1.clone()]);

        let p1 = inp.consume_player_input(0);
        let p2 = inp.consume_player_input(1);
        assert_eq!(p1.move_dir, Some(Direction::Left));
        assert!(!p1.plant_bomb);
        assert_eq!(p2.move_dir, Some(Direction::Down));
        assert!(p2.plant_bomb);

        // Explicitly swap pad assignments in Settings: Pad 1 -> P1, Pad 0 -> P2
        inp.bindings.gamepad.p1_pad = Some(1);
        inp.bindings.gamepad.p2_pad = Some(0);
        inp.poll_gamepads(&[pad0, pad1]);
        assert_eq!(inp.consume_player_input(0).move_dir, Some(Direction::Down));
        assert_eq!(inp.consume_player_input(1).move_dir, Some(Direction::Left));
    }
}
