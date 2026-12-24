//! ============================================================================
//! [CUSTOM FEATURES] Teslatron Restoration Custom Extensions
//! ============================================================================
//! Everything in this module is explicitly a **custom restoration feature**
//! beyond the original early-2000s Ninja Games Java Applet specification:
//!
//! 1. **Custom Mutators (`CustomRules`)**:
//!    - `kick_bombs`: Walk firmly into a bomb to slide it down open corridors.
//!    - `hyper_loot`: 2x power-up drop rate (68% vs authentic 34%).
//!    - `mega_start`: Start every player with 3 Bombs, 4 Range, and 3 Speed.
//!    - `arcade_polish`: Quick-Taunt keys (`1`-`4`), Bot comic speech banter,
//!      Multi-Kill / First Blood callouts, and Post-Match Awards.
//!
//! By default all gameplay-altering mutators (`kick_bombs`, `hyper_loot`,
//! `mega_start`) start OFF so matches obey 100% classic rules unless toggled
//! in the Match Lobby. `CustomRules::pure_classic()` disables everything here.

use std::collections::HashMap;

use crate::config::{
    Direction, Tile, MAX_BOMBS, MAX_RANGE, MAX_SPEED_LVL, POWERUP_DROP_CHANCE,
};
use crate::entities::{Bomb, Explosion, Player};
use crate::maps::Grid;
use crate::rng::Rng;

/// [CUSTOM FEATURE] Sliding speed (tiles/sec) for kicked bombs.
pub const BOMB_KICK_SPEED: f64 = 7.6;

/// [CUSTOM FEATURE] Power-up drop probability when Hyper Loot mutator is enabled.
pub const HYPER_LOOT_DROP_CHANCE: f64 = 0.68;

/// [CUSTOM FEATURE] Per-match custom ruleset toggled from the Match Lobby.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomRules {
    /// [CUSTOM] Walk into a solid bomb to kick it sliding down the lane.
    pub kick_bombs: bool,
    /// [CUSTOM] Double power-up drop rate from destroyed blue blocks.
    pub hyper_loot: bool,
    /// [CUSTOM] Start all players with 3 Bombs, 4 Blast Range, and 3 Speed.
    pub mega_start: bool,
    /// [CUSTOM] Arcade callouts (First Blood / Double KO), bot banter, 1-4 quick taunts & awards.
    pub arcade_polish: bool,
}

impl Default for CustomRules {
    fn default() -> Self {
        Self {
            kick_bombs: false,
            hyper_loot: false,
            mega_start: false,
            arcade_polish: true,
        }
    }
}

impl CustomRules {
    /// [CUSTOM] Strictly authentic 2002 rules with zero custom features active.
    pub fn pure_classic() -> Self {
        Self {
            kick_bombs: false,
            hyper_loot: false,
            mega_start: false,
            arcade_polish: false,
        }
    }

    /// [CUSTOM] True if any gameplay-altering custom mutator is active.
    pub fn has_gameplay_mutators(&self) -> bool {
        self.kick_bombs || self.hyper_loot || self.mega_start
    }

    /// [CUSTOM] Returns the active block power-up drop probability.
    pub fn effective_drop_chance(&self) -> f64 {
        if self.hyper_loot {
            HYPER_LOOT_DROP_CHANCE
        } else {
            POWERUP_DROP_CHANCE
        }
    }

    /// [CUSTOM] Applies Mega Start loadout to a newly spawned player if enabled.
    pub fn apply_starting_loadout(&self, player: &mut Player) {
        if self.mega_start {
            player.max_bombs = 3.min(MAX_BOMBS);
            player.bomb_range = 4.min(MAX_RANGE);
            player.speed_level = 3.min(MAX_SPEED_LVL);
        }
    }

    /// [CUSTOM] Short human-readable summary of active custom mutators for the UI/status bar.
    pub fn active_summary(&self) -> String {
        let mut tags = Vec::new();
        if self.kick_bombs {
            tags.push("Bomb Kick");
        }
        if self.hyper_loot {
            tags.push("2x Loot");
        }
        if self.mega_start {
            tags.push("Mega Start");
        }
        if tags.is_empty() {
            "Classic Rules".to_string()
        } else {
            format!("Custom: {}", tags.join(" + "))
        }
    }
}

/// [CUSTOM FEATURE] Continuous sliding kinematics attached to a kicked `Bomb`.
#[derive(Debug, Clone, Copy)]
pub struct BombSlideState {
    pub fx: f64,
    pub fy: f64,
    pub dir: Direction,
}

impl BombSlideState {
    pub fn new(x: i32, y: i32, dir: Direction) -> Self {
        Self {
            fx: x as f64,
            fy: y as f64,
            dir,
        }
    }
}

/// [CUSTOM FEATURE] Checks if a tile ahead is open for a kicked bomb to slide into.
pub fn can_bomb_slide_into(
    tx: i32,
    ty: i32,
    bomb_idx: usize,
    grid: &Grid,
    bombs: &[Bomb],
    players: &[Player],
) -> bool {
    if !Grid::in_bounds(tx, ty) || grid.is_solid(tx, ty) {
        return false;
    }
    for (i, other) in bombs.iter().enumerate() {
        if i != bomb_idx && !other.exploded && other.x == tx && other.y == ty {
            return false;
        }
    }
    for p in players {
        if p.alive && p.tile_x() == tx && p.tile_y() == ty {
            return false;
        }
    }
    true
}

/// [CUSTOM FEATURE] Attempts to kick the bomb directly in front of `kicker` along `dir`.
/// Returns `true` if a bomb was set in motion.
pub fn try_kick_bomb_ahead(
    kicker_idx: usize,
    dir: Direction,
    grid: &Grid,
    bombs: &mut [Bomb],
    players: &[Player],
) -> bool {
    let kicker = &players[kicker_idx];
    let (dx, dy) = dir.delta();
    let bx = kicker.tile_x() + dx;
    let by = kicker.tile_y() + dy;

    let Some(b_idx) = bombs
        .iter()
        .position(|b| !b.exploded && b.x == bx && b.y == by && !b.can_pass(kicker.id))
    else {
        return false;
    };

    // Only kick if already stationary (or sliding differently) AND the next tile ahead is clear
    let next_x = bx + dx;
    let next_y = by + dy;
    if !can_bomb_slide_into(next_x, next_y, b_idx, grid, bombs, players) {
        return false;
    }
    if bombs[b_idx]
        .custom_slide
        .is_some_and(|s| s.dir == dir)
    {
        return false;
    }

    bombs[b_idx].custom_slide = Some(BombSlideState::new(bx, by, dir));
    bombs[b_idx].pass_through_ids.clear();
    true
}

/// [CUSTOM FEATURE] Advances all sliding bombs smoothly along corridors, snapping cleanly
/// on obstacles and triggering immediate chain blasts if a bomb slides into active fire.
pub fn step_sliding_bombs(
    dt: f64,
    grid: &Grid,
    bombs: &mut [Bomb],
    explosions: &[Explosion],
    players: &[Player],
) {
    let count = bombs.len();
    for i in 0..count {
        if bombs[i].exploded {
            bombs[i].custom_slide = None;
            continue;
        }
        let Some(mut slide) = bombs[i].custom_slide else {
            continue;
        };

        let (dx, dy) = slide.dir.delta();
        let step = BOMB_KICK_SPEED * dt;
        let next_fx = slide.fx + (dx as f64) * step;
        let next_fy = slide.fy + (dy as f64) * step;

        let cur_tile_x = slide.fx.round() as i32;
        let cur_tile_y = slide.fy.round() as i32;
        let lead_x = if dx > 0 {
            (next_fx + 0.45).floor() as i32
        } else if dx < 0 {
            (next_fx - 0.45).ceil() as i32
        } else {
            cur_tile_x
        };
        let lead_y = if dy > 0 {
            (next_fy + 0.45).floor() as i32
        } else if dy < 0 {
            (next_fy - 0.45).ceil() as i32
        } else {
            cur_tile_y
        };

        if (lead_x != cur_tile_x || lead_y != cur_tile_y)
            && !can_bomb_slide_into(lead_x, lead_y, i, grid, bombs, players)
        {
            // Snap cleanly to the center of the last valid tile and stop
            bombs[i].x = cur_tile_x;
            bombs[i].y = cur_tile_y;
            bombs[i].custom_slide = None;
        } else {
            slide.fx = next_fx;
            slide.fy = next_fy;
            bombs[i].x = slide.fx.round() as i32;
            bombs[i].y = slide.fy.round() as i32;
            bombs[i].custom_slide = Some(slide);
        }

        // If a kicked bomb enters an active explosion tile, trigger immediate chain detonation
        let bx = bombs[i].x;
        let by = bombs[i].y;
        let hit_fire = explosions
            .iter()
            .any(|ex| ex.tiles.iter().any(|&(tx, ty)| tx == bx && ty == by));
        if hit_fire {
            bombs[i].custom_slide = None;
            bombs[i].trigger_chain();
        }
    }
}

/// [CUSTOM FEATURE] Quick-taunt comic speech bubble hotkeys (`1`–`4` while not typing).
pub const QUICK_TAUNTS: [&str; 4] = ["GG!", "Watch out!", "Nice blast!", "Haha!"];

pub fn quick_taunt_by_index(idx: usize) -> Option<&'static str> {
    QUICK_TAUNTS.get(idx).copied()
}

pub fn quick_taunt_for_key(code: &str) -> Option<&'static str> {
    match code {
        "Digit1" => quick_taunt_by_index(0),
        "Digit2" => quick_taunt_by_index(1),
        "Digit3" => quick_taunt_by_index(2),
        "Digit4" => quick_taunt_by_index(3),
        _ => None,
    }
}

/// [CUSTOM FEATURE] Retro arcade callout banner shown briefly over the arena on big plays.
#[derive(Debug, Clone)]
pub struct ArcadeCallout {
    pub title: String,
    pub subtitle: String,
    pub color: &'static str,
    pub timer: f64,
    pub max_timer: f64,
}

/// [CUSTOM FEATURE] Per-player match telemetry for custom Post-Match Awards.
#[derive(Debug, Clone, Default)]
pub struct PlayerMatchStats {
    pub bombs_planted: u32,
    pub blocks_blasted: u32,
    pub powerups_collected: u32,
    pub bombs_kicked: u32,
    pub chain_detonations: u32,
}

/// [CUSTOM FEATURE] Tracks arcade callouts, multi-kill windows, bot banter cooldowns, and awards.
#[derive(Debug, Clone, Default)]
pub struct CustomMatchState {
    pub first_blood_claimed: bool,
    pub active_callout: Option<ArcadeCallout>,
    pub bot_chat_cooldown: f64,
    killer_streaks: HashMap<u32, (u32, f64)>,
    pub telemetry: HashMap<u32, PlayerMatchStats>,
}

impl CustomMatchState {
    pub fn update(&mut self, dt: f64) {
        if let Some(ref mut c) = self.active_callout {
            c.timer -= dt;
            if c.timer <= 0.0 {
                self.active_callout = None;
            }
        }
        if self.bot_chat_cooldown > 0.0 {
            self.bot_chat_cooldown = (self.bot_chat_cooldown - dt).max(0.0);
        }
        for (_, timer) in self.killer_streaks.values_mut() {
            if *timer > 0.0 {
                *timer = (*timer - dt).max(0.0);
            }
        }
    }

    pub fn record_bomb_planted(&mut self, player_id: u32) {
        self.telemetry.entry(player_id).or_default().bombs_planted += 1;
    }

    pub fn record_block_blasted(&mut self, player_id: u32) {
        self.telemetry.entry(player_id).or_default().blocks_blasted += 1;
    }

    pub fn record_powerup(&mut self, player_id: u32) {
        self.telemetry
            .entry(player_id)
            .or_default()
            .powerups_collected += 1;
    }

    pub fn record_bomb_kicked(&mut self, player_id: u32) {
        self.telemetry.entry(player_id).or_default().bombs_kicked += 1;
    }

    pub fn record_chain_detonation(&mut self, player_id: u32) {
        self.telemetry
            .entry(player_id)
            .or_default()
            .chain_detonations += 1;
    }

    /// [CUSTOM FEATURE] Registers an elimination and emits a retro arcade callout banner if earned.
    pub fn on_elimination(
        &mut self,
        killer_id: Option<u32>,
        killer_name: Option<&str>,
        victim_name: &str,
        enabled: bool,
    ) -> bool {
        let mut special_fanfare = false;
        let Some(kid) = killer_id else {
            return false;
        };

        let entry = self.killer_streaks.entry(kid).or_insert((0, 0.0));
        if entry.1 > 0.0 {
            entry.0 += 1;
        } else {
            entry.0 = 1;
        }
        entry.1 = 4.5;
        let multi = entry.0;

        if !enabled {
            return false;
        }

        let kname = killer_name.unwrap_or("Pilot");
        if multi >= 3 {
            self.push_callout(
                "MEGA KO!",
                format!("{kname} is unstoppable! ({multi}x)"),
                "#ff2e88",
                2.0,
            );
            special_fanfare = true;
        } else if multi == 2 {
            self.push_callout(
                "DOUBLE KO!",
                format!("{kname} blasted {victim_name}!"),
                "#ffae00",
                1.8,
            );
            special_fanfare = true;
        } else if !self.first_blood_claimed {
            self.first_blood_claimed = true;
            self.push_callout(
                "FIRST BLOOD!",
                format!("{kname} eliminated {victim_name}!"),
                "#ff4b2b",
                1.6,
            );
            special_fanfare = true;
        }

        special_fanfare
    }

    fn push_callout(&mut self, title: &str, subtitle: String, color: &'static str, duration: f64) {
        self.active_callout = Some(ArcadeCallout {
            title: title.to_string(),
            subtitle,
            color,
            timer: duration,
            max_timer: duration,
        });
    }

    /// [CUSTOM FEATURE] Picks a short retro comic speech bubble line for a bot reaction.
    pub fn maybe_bot_banter(&mut self, kind: BotBanterKind, rng: &mut Rng) -> Option<&'static str> {
        if self.bot_chat_cooldown > 0.0 {
            return None;
        }
        let chance = match kind {
            BotBanterKind::Victory => 0.90,
            BotBanterKind::ScoredKo => 0.55,
            BotBanterKind::TookDamage => 0.30,
        };
        if rng.next_f64() > chance {
            return None;
        }
        self.bot_chat_cooldown = match kind {
            BotBanterKind::Victory => 1.5,
            _ => 4.2,
        };
        let pool: &[&str] = match kind {
            BotBanterKind::ScoredKo => &["Gotcha!", "Boom!", "Zap!", "Too slow!"],
            BotBanterKind::TookDamage => &["Ouch!", "Hey!", "Close one!", "Whoa!"],
            BotBanterKind::Victory => &["GG!", "Tesla power!", "Good game!"],
        };
        Some(pool[rng.gen_range(pool.len())])
    }

    /// [CUSTOM FEATURE] Computes a crisp one-line Post-Match Award badge for the human player.
    pub fn player_award_label(&self, player_id: u32, won: bool) -> String {
        let stats = self.telemetry.get(&player_id).cloned().unwrap_or_default();
        let title = if won && stats.bombs_kicked >= 2 {
            "Kick Striker"
        } else if stats.chain_detonations >= 3 {
            "Chain Master"
        } else if stats.blocks_blasted >= 14 {
            "Demolitionist"
        } else if stats.powerups_collected >= 5 {
            "Loot Hunter"
        } else if won {
            "Arena MVP"
        } else if stats.bombs_planted >= 8 {
            "Spark Bomber"
        } else {
            "Contender"
        };
        if stats.bombs_kicked > 0 {
            format!(
                "{title} ({} blocks · {} loot · {} kicks)",
                stats.blocks_blasted, stats.powerups_collected, stats.bombs_kicked
            )
        } else {
            format!(
                "{title} ({} blocks · {} loot)",
                stats.blocks_blasted, stats.powerups_collected
            )
        }
    }
}

/// [CUSTOM FEATURE] Event triggers for bot speech-bubble banter.
#[derive(Debug, Clone, Copy)]
pub enum BotBanterKind {
    ScoredKo,
    TookDamage,
    Victory,
}

/// [CUSTOM FEATURE] Helper check for whether a map tile is a floor tile.
#[allow(dead_code)]
pub fn is_open_floor(grid: &Grid, x: i32, y: i32) -> bool {
    Grid::in_bounds(x, y) && grid.get(x, y) == Tile::Floor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_rules_default_keeps_gameplay_authentic() {
        let def = CustomRules::default();
        assert!(!def.has_gameplay_mutators());
        assert_eq!(def.effective_drop_chance(), POWERUP_DROP_CHANCE);
        assert_eq!(def.active_summary(), "Classic Rules");

        let mut custom = def;
        custom.kick_bombs = true;
        custom.hyper_loot = true;
        assert!(custom.has_gameplay_mutators());
        assert_eq!(custom.effective_drop_chance(), HYPER_LOOT_DROP_CHANCE);
        assert!(custom.active_summary().contains("Bomb Kick"));
    }

    #[test]
    fn custom_quick_taunts_and_multi_ko_callouts_work() {
        assert_eq!(quick_taunt_for_key("Digit1"), Some("GG!"));
        assert_eq!(quick_taunt_for_key("Digit4"), Some("Haha!"));
        assert_eq!(quick_taunt_for_key("Digit9"), None);

        let mut st = CustomMatchState::default();
        assert!(st.on_elimination(Some(1), Some("posion"), "Bot 2", true));
        assert_eq!(
            st.active_callout.as_ref().map(|c| c.title.as_str()),
            Some("FIRST BLOOD!")
        );

        assert!(st.on_elimination(Some(1), Some("posion"), "Bot 3", true));
        assert_eq!(
            st.active_callout.as_ref().map(|c| c.title.as_str()),
            Some("DOUBLE KO!")
        );

        assert!(st.on_elimination(Some(1), Some("posion"), "Bot 4", true));
        assert_eq!(
            st.active_callout.as_ref().map(|c| c.title.as_str()),
            Some("MEGA KO!")
        );
    }
}
