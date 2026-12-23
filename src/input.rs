use std::collections::HashSet;

use crate::config::Direction;
use crate::game::PlayerInputState;

/// Direction-stack keyboard input controller supporting first-class WASD + Arrows in solo play
/// and split Arrows (P1) / WASD (P2) in local two-player mode.
#[derive(Default)]
pub struct InputState {
    keys: HashSet<String>,
    just_pressed: HashSet<String>,
    /// Unified most-recent direction stack for solo play (Arrows + WASD share equal priority).
    solo_dir_stack: Vec<Direction>,
    p1_arrow_stack: Vec<Direction>,
    p2_wasd_stack: Vec<Direction>,
    pub local_two_player: bool,
}

impl InputState {
    pub fn on_key_down(&mut self, code: &str) {
        if !self.keys.contains(code) {
            self.just_pressed.insert(code.to_string());
            if let Some(d) = arrow_dir(code) {
                self.p1_arrow_stack.retain(|&x| x != d);
                self.p1_arrow_stack.push(d);
                self.solo_dir_stack.retain(|&x| x != d);
                self.solo_dir_stack.push(d);
            }
            if let Some(d) = wasd_dir(code) {
                self.p2_wasd_stack.retain(|&x| x != d);
                self.p2_wasd_stack.push(d);
                self.solo_dir_stack.retain(|&x| x != d);
                self.solo_dir_stack.push(d);
            }
        }
        self.keys.insert(code.to_string());
    }

    pub fn on_key_up(&mut self, code: &str) {
        self.keys.remove(code);
        if let Some(d) = arrow_dir(code) {
            self.p1_arrow_stack.retain(|&x| x != d);
            if !self.is_dir_held_by_wasd(d) {
                self.solo_dir_stack.retain(|&x| x != d);
            }
        }
        if let Some(d) = wasd_dir(code) {
            self.p2_wasd_stack.retain(|&x| x != d);
            if !self.is_dir_held_by_arrow(d) {
                self.solo_dir_stack.retain(|&x| x != d);
            }
        }
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.just_pressed.clear();
        self.solo_dir_stack.clear();
        self.p1_arrow_stack.clear();
        self.p2_wasd_stack.clear();
    }

    pub fn consume_player_input(&mut self, player_index: u8) -> PlayerInputState {
        if player_index == 0 {
            let move_dir = if self.local_two_player {
                self.p1_arrow_stack.last().copied()
            } else {
                self.solo_dir_stack.last().copied()
            };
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
            let move_dir = self.p2_wasd_stack.last().copied();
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

    fn is_dir_held_by_arrow(&self, dir: Direction) -> bool {
        self.p1_arrow_stack.contains(&dir)
    }

    fn is_dir_held_by_wasd(&self, dir: Direction) -> bool {
        self.p2_wasd_stack.contains(&dir)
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
