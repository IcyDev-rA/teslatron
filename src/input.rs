use std::collections::HashSet;

use crate::config::Direction;
use crate::game::PlayerInputState;

#[derive(Default)]
pub struct InputState {
    keys: HashSet<String>,
    just_pressed: HashSet<String>,
    p1_dir_stack: Vec<Direction>,
    p2_dir_stack: Vec<Direction>,
    pub local_two_player: bool,
}

impl InputState {
    pub fn on_key_down(&mut self, code: &str) {
        if !self.keys.contains(code) {
            self.just_pressed.insert(code.to_string());
            if let Some(d) = arrow_dir(code) {
                self.p1_dir_stack.retain(|&x| x != d);
                self.p1_dir_stack.push(d);
            }
            if let Some(d) = wasd_dir(code) {
                self.p2_dir_stack.retain(|&x| x != d);
                self.p2_dir_stack.push(d);
            }
        }
        self.keys.insert(code.to_string());
    }

    pub fn on_key_up(&mut self, code: &str) {
        self.keys.remove(code);
        if let Some(d) = arrow_dir(code) {
            self.p1_dir_stack.retain(|&x| x != d);
        }
        if let Some(d) = wasd_dir(code) {
            self.p2_dir_stack.retain(|&x| x != d);
        }
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.just_pressed.clear();
        self.p1_dir_stack.clear();
        self.p2_dir_stack.clear();
    }

    pub fn consume_player_input(&mut self, player_index: u8) -> PlayerInputState {
        if player_index == 0 {
            let move_dir = self
                .p1_dir_stack
                .last()
                .copied()
                .or_else(|| {
                    if !self.local_two_player {
                        self.p2_dir_stack.last().copied()
                    } else {
                        None
                    }
                });
            let mut bomb = self.just_pressed.remove("Space");
            if !self.local_two_player {
                bomb |= self.just_pressed.remove("KeyE");
                bomb |= self.just_pressed.remove("ShiftLeft");
            }
            PlayerInputState {
                move_dir,
                plant_bomb: bomb,
            }
        } else {
            let move_dir = self.p2_dir_stack.last().copied();
            let bomb = self.just_pressed.remove("ShiftLeft")
                | self.just_pressed.remove("KeyE")
                | self.just_pressed.remove("KeyQ");
            PlayerInputState {
                move_dir,
                plant_bomb: bomb,
            }
        }
    }

    pub fn end_frame(&mut self) {
        self.just_pressed.clear();
    }
}

fn arrow_dir(code: &str) -> Option<Direction> {
    match code {
        "ArrowUp" => Some(Direction::Up),
        "ArrowDown" => Some(Direction::Down),
        "ArrowLeft" => Some(Direction::Left),
        "ArrowRight" => Some(Direction::Right),
        _ => None,
    }
}

fn wasd_dir(code: &str) -> Option<Direction> {
    match code {
        "KeyW" => Some(Direction::Up),
        "KeyS" => Some(Direction::Down),
        "KeyA" => Some(Direction::Left),
        "KeyD" => Some(Direction::Right),
        _ => None,
    }
}
