use crate::bot_ai::{BotPlanner, DangerMap};
use crate::config::{
    bot_face_preset, default_seat_suit, Difficulty, Direction, PowerUpType, Tile,
    BOMB_PASS_THROUGH_DIST, CORNER_ASSIST, COUNTDOWN_SECONDS, GO_DISPLAY_SECONDS, GRID_H, GRID_W,
    HALF_TILE_GLITCH_TOL, HURT_ZAP_DURATION, MATCH_DURATION, NAMEPLATE_SECONDS, SPAWN_POINTS,
};
// [CUSTOM FEATURE] Isolated custom ruleset, Bomb Kick, callouts, bot banter & match awards
use crate::custom::{self, BotBanterKind, CustomMatchState, CustomRules};
use crate::entities::{Bomb, Explosion, ExplosionRay, Player, PowerUp, SeatConfig, Spark};
use crate::maps::{Grid, MapId};
use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    Countdown,
    Playing,
    Finished,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerInputState {
    pub move_dir: Option<Direction>,
    pub plant_bomb: bool,
}

/// Immutable match startup configuration passed into `Game::from_config`.
#[derive(Debug, Clone, Copy)]
pub struct MatchConfig {
    pub map_id: MapId,
    pub duration_secs: f64,
    pub is_preview_demo: bool,
    pub sudden_death_enabled: bool,
    pub seed: Option<u32>,
    /// [CUSTOM FEATURE] Optional custom ruleset (defaults to pure classic gameplay rules).
    pub custom_rules: CustomRules,
}

impl MatchConfig {
    pub fn standard(map_id: MapId) -> Self {
        Self {
            map_id,
            duration_secs: MATCH_DURATION,
            is_preview_demo: false,
            sudden_death_enabled: true,
            seed: None,
            custom_rules: CustomRules::default(),
        }
    }
}

/// Encapsulated camera shake effect triggered by high-voltage blasts and eliminations.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScreenShake {
    pub timer: f64,
    pub max_duration: f64,
    pub intensity: f64,
}

impl ScreenShake {
    pub fn trigger(&mut self, duration: f64, amplitude: f64) {
        if duration >= self.timer {
            self.timer = duration;
            self.max_duration = duration.max(0.01);
        }
        self.intensity = self.intensity.max(amplitude);
    }

    pub fn tick(&mut self, dt: f64) {
        if self.timer > 0.0 {
            self.timer = (self.timer - dt).max(0.0);
            if self.timer <= 0.0 {
                self.intensity = 0.0;
                self.max_duration = 0.0;
            }
        }
    }

    pub fn offset(&self) -> Option<(f64, f64)> {
        if self.timer <= 0.0 || self.max_duration <= 0.0 {
            return None;
        }
        let progress = (self.timer / self.max_duration).clamp(0.0, 1.0);
        // Linear decay with timer-anchored phase so every blast starts cleanly at peak offset
        let amp = self.intensity * progress;
        let phase = (self.max_duration - self.timer) * 68.0;
        let ox = (phase.cos() * amp).round();
        let oy = ((phase * 1.37).sin() * amp).round();
        if ox == 0.0 && oy == 0.0 {
            None
        } else {
            Some((ox, oy))
        }
    }
}

/// Number of final center tiles left open for the Sudden Death showdown (3x3 center box).
const SUDDEN_DEATH_SAFE_CENTER_TILES: usize = 9;

/// Encapsulated Sudden Death subsystem that spirals closing walls inward during the final 30s.
#[derive(Debug, Clone)]
pub struct SuddenDeathController {
    pub enabled: bool,
    pub active: bool,
    pub banner_timer: f64,
    block_timer: f64,
    block_interval: f64,
    spiral: Vec<(i32, i32)>,
    index: usize,
}

impl SuddenDeathController {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            active: false,
            banner_timer: 0.0,
            block_timer: 0.0,
            block_interval: 0.22,
            spiral: build_spiral_order(),
            index: 0,
        }
    }

    pub fn try_activate(&mut self, time_remaining: f64, is_preview_demo: bool, grid: &Grid) -> bool {
        if self.enabled && !is_preview_demo && time_remaining <= 30.0 && !self.active {
            self.active = true;
            self.banner_timer = 2.4;
            self.block_timer = 1.0;

            // Count non-wall tiles outside the final 3x3 center box so Sudden Death finishes
            // closing with ~4-5 seconds left on the clock across both sparse and dense maps.
            let stop_idx = self.spiral.len().saturating_sub(SUDDEN_DEATH_SAFE_CENTER_TILES);
            let closable = self.spiral[self.index..stop_idx]
                .iter()
                .filter(|&&(cx, cy)| grid.get(cx, cy) != Tile::Wall)
                .count();
            let target_closing_secs = (time_remaining - 7.5).clamp(12.0, 22.5);
            self.block_interval = (target_closing_secs / (closable.max(1) as f64)).clamp(0.14, 0.26);
            true
        } else {
            false
        }
    }

    pub fn is_finished(&self) -> bool {
        self.index + SUDDEN_DEATH_SAFE_CENTER_TILES >= self.spiral.len()
    }

    /// Advances closing walls and returns indices of any living players crushed this tick.
    pub fn step(
        &mut self,
        dt: f64,
        grid: &mut Grid,
        powerups: &mut Vec<PowerUp>,
        bombs: &mut Vec<Bomb>,
        players: &mut [Player],
    ) -> Vec<usize> {
        if self.banner_timer > 0.0 {
            self.banner_timer = (self.banner_timer - dt).max(0.0);
        }
        let mut crushed_players = Vec::new();
        if !self.active || self.is_finished() {
            return crushed_players;
        }
        self.block_timer -= dt;

        // Loop handles multiple closures cleanly if dt exceeds block_interval (e.g. fast-forward spectate)
        while self.block_timer <= 0.0 && !self.is_finished() {
            let mut placed = false;
            // Skip tiles that are already indestructible walls so closing speed stays uniform across all maps
            while self.index + SUDDEN_DEATH_SAFE_CENTER_TILES < self.spiral.len() {
                let (cx, cy) = self.spiral[self.index];
                self.index += 1;
                if grid.get(cx, cy) != Tile::Wall {
                    self.block_timer += self.block_interval;
                    grid.set(cx, cy, Tile::Wall);
                    powerups.retain(|pu| pu.x != cx || pu.y != cy);

                    // Refund active_bombs before removing crushed bombs so owners never leak bomb capacity
                    let mut crushed_owners: Vec<u32> = Vec::new();
                    bombs.retain(|b| {
                        if b.x == cx && b.y == cy {
                            if !b.exploded {
                                crushed_owners.push(b.owner_id);
                            }
                            false
                        } else {
                            true
                        }
                    });
                    for owner_id in crushed_owners {
                        if let Some(owner) = players.iter_mut().find(|p| p.id == owner_id) {
                            owner.active_bombs = owner.active_bombs.saturating_sub(1);
                        }
                    }

                    for (i, p) in players.iter().enumerate() {
                        if p.alive && p.tile_x() == cx && p.tile_y() == cy && !crushed_players.contains(&i) {
                            crushed_players.push(i);
                        }
                    }
                    placed = true;
                    break;
                }
            }
            if !placed {
                break;
            }
        }
        crushed_players
    }

    /// Returns the next `max_count` non-wall spiral tiles that Sudden Death will crush,
    /// enabling Hard/Master bots to migrate toward the center before getting boxed in.
    pub fn upcoming_tiles(&self, grid: &Grid, time_remaining: f64, max_count: usize) -> Vec<(i32, i32)> {
        if !self.enabled || (!self.active && time_remaining > 35.0) {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(max_count);
        let mut idx = self.index;
        while idx + SUDDEN_DEATH_SAFE_CENTER_TILES < self.spiral.len() && out.len() < max_count {
            let (cx, cy) = self.spiral[idx];
            idx += 1;
            if grid.get(cx, cy) != Tile::Wall {
                out.push((cx, cy));
            }
        }
        out
    }
}

#[derive(Debug, Clone)]
pub enum GameEvent {
    PlayBombPlant,
    PlayExplosion(u8),
    PlayPowerUp(PowerUpType),
    PlayDamage,
    PlayElimination,
    PlayCountdown(bool),
    PlaySuddenDeath,
    PlayWallDrop,
    PlayVictory,
    PlayChatPop,
    /// [CUSTOM FEATURE] Bomb Kick sound effect trigger.
    PlayBombKick,
    /// [CUSTOM FEATURE] First Blood / Multi-KO arcade callout fanfare trigger.
    PlayCallout,
    RosterChanged,
    SystemLog(String),
    MatchEnded {
        p1_won: bool,
        p1_eliminations: u32,
        /// [CUSTOM FEATURE] Post-Match Award label computed from `CustomMatchState`.
        p1_award: Option<String>,
    },
}

pub struct Game {
    pub map_id: MapId,
    pub is_preview_demo: bool,
    /// [CUSTOM FEATURE] Active custom mutator ruleset for this match.
    pub custom_rules: CustomRules,
    /// [CUSTOM FEATURE] Per-match callouts, telemetry, and bot banter state.
    pub custom_state: CustomMatchState,

    pub grid: Grid,
    pub players: Vec<Player>,
    pub bombs: Vec<Bomb>,
    pub explosions: Vec<Explosion>,
    pub powerups: Vec<PowerUp>,
    pub sparks: Vec<Spark>,

    pub phase: GamePhase,
    pub countdown_timer: f64,
    pub last_countdown_num: i32,
    pub go_timer: f64,
    pub nameplate_timer: f64,
    pub time_remaining: f64,
    pub elapsed: f64,

    pub sudden_death: SuddenDeathController,
    pub shake: ScreenShake,

    pub winner_id: Option<u32>,
    pub winner_message: String,
    demo_restart_timer: f64,

    pub arena_feed: Vec<(String, f64)>,
    pub chat_typing: bool,
    pub paused: bool,

    pub rng: Rng,
    pub events: Vec<GameEvent>,
    next_explosion_id: u64,
}

impl Game {
    pub fn from_config(config: MatchConfig, seats: &[SeatConfig]) -> Self {
        let mut rng = match config.seed {
            Some(s) => Rng::from_seed(s),
            None => Rng::from_entropy(),
        };
        let grid = Grid::generate(config.map_id, &mut rng);
        let mut powerups = Vec::new();
        for (x, y, kind) in config.map_id.preset_powerups() {
            powerups.push(PowerUp::new(x, y, kind, None));
        }

        let players = seats
            .iter()
            .enumerate()
            .map(|(idx, seat)| {
                let sp = SPAWN_POINTS[idx % SPAWN_POINTS.len()];
                let delay = rng.next_f64() * 0.15;
                let mut player = Player::from_seat(seat, idx, sp.x, sp.y, sp.dir, delay);
                // [CUSTOM FEATURE] Apply Mega Start starting loadout when toggled on
                config.custom_rules.apply_starting_loadout(&mut player);
                player
            })
            .collect();

        Self {
            map_id: config.map_id,
            is_preview_demo: config.is_preview_demo,
            custom_rules: config.custom_rules,
            custom_state: CustomMatchState::default(),
            grid,
            players,
            bombs: Vec::new(),
            explosions: Vec::new(),
            powerups,
            sparks: Vec::new(),
            phase: if config.is_preview_demo {
                GamePhase::Playing
            } else {
                GamePhase::Countdown
            },
            countdown_timer: if config.is_preview_demo {
                0.0
            } else {
                COUNTDOWN_SECONDS
            },
            last_countdown_num: (COUNTDOWN_SECONDS as i32) + 1,
            go_timer: 0.0,
            nameplate_timer: if config.is_preview_demo {
                0.0
            } else {
                NAMEPLATE_SECONDS
            },
            time_remaining: config.duration_secs,
            elapsed: 0.0,
            sudden_death: SuddenDeathController::new(config.sudden_death_enabled),
            shake: ScreenShake::default(),
            winner_id: None,
            winner_message: String::new(),
            demo_restart_timer: 2.5,
            arena_feed: Vec::new(),
            chat_typing: false,
            paused: false,
            rng,
            events: vec![GameEvent::RosterChanged],
            next_explosion_id: 1,
        }
    }

    pub fn new(
        map_id: MapId,
        seats: &[SeatConfig],
        is_preview_demo: bool,
        sudden_death_enabled: bool,
        seed: Option<u32>,
    ) -> Self {
        Self::from_config(
            MatchConfig {
                map_id,
                duration_secs: MATCH_DURATION,
                is_preview_demo,
                sudden_death_enabled,
                seed,
                custom_rules: CustomRules::default(),
            },
            seats,
        )
    }

    pub fn say_as_primary(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut speaker_name = "Player".to_string();
        if let Some(p) = self.players.iter_mut().find(|p| p.local_player_index == Some(0)) {
            speaker_name = p.name.clone();
            p.speech_text = Some(trimmed.to_string());
            p.speech_timer = 3.8;
        }
        self.push_arena_feed(format!("{speaker_name}: {trimmed}"));
        if !self.is_preview_demo {
            self.events.push(GameEvent::PlayChatPop);
        }
    }

    fn say_as_player_idx(&mut self, idx: usize, text: &str, duration: f64) {
        if let Some(p) = self.players.get_mut(idx) {
            p.speech_text = Some(text.to_string());
            p.speech_timer = duration;
        }
    }

    pub fn push_arena_feed(&mut self, line: String) {
        self.arena_feed.push((line, 6.0));
        if self.arena_feed.len() > 4 {
            self.arena_feed.remove(0);
        }
    }

    pub fn new_demo() -> Self {
        let seats = demo_seats();
        Self::new(MapId::Standard, &seats, true, false, None)
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn primary_human(&self) -> Option<&Player> {
        self.players.iter().find(|p| p.local_player_index == Some(0))
    }

    pub fn all_humans_eliminated(&self) -> bool {
        let mut saw_human = false;
        for p in &self.players {
            if p.local_player_index.is_some() {
                saw_human = true;
                if p.alive {
                    return false;
                }
            }
        }
        saw_human
    }

    pub fn step(&mut self, dt: f64, p1_input: PlayerInputState, p2_input: PlayerInputState) {
        if self.paused {
            return;
        }
        self.elapsed += dt;

        self.shake.tick(dt);

        // Tick speech bubbles & fading arena chat feed across all phases
        for p in &mut self.players {
            if p.speech_timer > 0.0 {
                p.speech_timer = (p.speech_timer - dt).max(0.0);
                if p.speech_timer <= 0.0 {
                    p.speech_text = None;
                }
            }
        }
        for (_, t) in &mut self.arena_feed {
            *t -= dt;
        }
        self.arena_feed.retain(|(_, t)| *t > 0.0);

        // 1. Pre-match 3..2..1..GO! countdown
        if self.phase == GamePhase::Countdown {
            self.countdown_timer -= dt;
            let current_num = self.countdown_timer.ceil() as i32;
            if current_num < self.last_countdown_num && current_num >= 1 {
                self.last_countdown_num = current_num;
                if !self.is_preview_demo {
                    self.events.push(GameEvent::PlayCountdown(false));
                }
            }
            if self.countdown_timer <= 0.0 {
                self.phase = GamePhase::Playing;
                self.go_timer = GO_DISPLAY_SECONDS;
                if !self.is_preview_demo {
                    self.events.push(GameEvent::PlayCountdown(true));
                }
            }
            self.update_sparks(dt);
            return;
        }

        if self.go_timer > 0.0 {
            self.go_timer = (self.go_timer - dt).max(0.0);
        }
        if self.nameplate_timer > 0.0 {
            self.nameplate_timer = (self.nameplate_timer - dt).max(0.0);
        }

        // 2. Finished state
        if self.phase == GamePhase::Finished {
            for p in &mut self.players {
                if !p.alive {
                    p.death_elapsed += dt;
                }
            }
            self.grid.update(dt);
            self.update_explosions(dt);
            self.update_sparks(dt);
            if self.is_preview_demo {
                self.demo_restart_timer -= dt;
                if self.demo_restart_timer <= 0.0 {
                    *self = Self::new_demo();
                }
            }
            return;
        }

        // [CUSTOM FEATURE] Tick callout banners, multi-KO timers, and bot banter cooldowns
        self.custom_state.update(dt);

        // Advance death crumble animations for eliminated players
        for p in &mut self.players {
            if !p.alive {
                p.death_elapsed += dt;
            }
        }

        // 3. Match timer & Sudden Death
        self.time_remaining -= dt;
        if self
            .sudden_death
            .try_activate(self.time_remaining, self.is_preview_demo, &self.grid)
        {
            self.events.push(GameEvent::PlaySuddenDeath);
            self.push_arena_feed("SUDDEN DEATH! Walls are closing in!".into());
            self.events
                .push(GameEvent::SystemLog("Sudden Death! Walls are closing in!".into()));
        }
        let prev_sd_idx = self.sudden_death.index;
        let crushed = self.sudden_death.step(
            dt,
            &mut self.grid,
            &mut self.powerups,
            &mut self.bombs,
            &mut self.players,
        );
        if self.sudden_death.index > prev_sd_idx && !self.is_preview_demo {
            self.events.push(GameEvent::PlayWallDrop);
        }
        if !crushed.is_empty() {
            for victim_idx in crushed {
                self.players[victim_idx].lives = 1;
                self.apply_damage(victim_idx, None);
            }
            self.check_win_condition();
            if self.phase == GamePhase::Finished {
                return;
            }
        }

        if self.time_remaining <= 0.0 {
            self.time_remaining = 0.0;
            self.resolve_time_up();
            return;
        }

        // 4. Build shared BotAI danger map & planner (including Sudden Death spiral lookahead)
        let dm = DangerMap::build(&self.grid, &self.bombs, &self.explosions);
        let upcoming_sd = self.sudden_death.upcoming_tiles(&self.grid, self.time_remaining, 16);

        // 5. Decide actions for all players & bots
        let mut actions: Vec<(Option<Direction>, bool)> = Vec::with_capacity(self.players.len());
        let mut bot_updates: Vec<(usize, crate::entities::BotAiState)> = Vec::new();
        {
            let planner = BotPlanner::new(
                &self.players,
                &self.grid,
                &self.bombs,
                &self.powerups,
                &dm,
                &upcoming_sd,
            );
            for (i, p) in self.players.iter().enumerate() {
                if !p.alive || p.is_zapped() {
                    actions.push((None, false));
                    continue;
                }
                if p.is_bot {
                    let (dec, next_ai) = planner.decide(i, dt, &mut self.rng);
                    bot_updates.push((i, next_ai));
                    actions.push((dec.move_dir, dec.plant_bomb));
                } else {
                    let inp = match p.local_player_index {
                        Some(0) => p1_input,
                        Some(1) => p2_input,
                        _ => PlayerInputState::default(),
                    };
                    actions.push((inp.move_dir, inp.plant_bomb));
                }
            }
        }
        for (i, next_ai) in bot_updates {
            self.players[i].ai = next_ai;
        }

        // 6. Apply timers, bomb placement, smooth movement, and classic half-tile block walk desync glitch
        for i in 0..self.players.len() {
            if !self.players[i].alive {
                continue;
            }
            if self.players[i].hurt_flash > 0.0 {
                self.players[i].hurt_flash = (self.players[i].hurt_flash - dt).max(0.0);
            }
            if self.players[i].heart_pop_timer > 0.0 {
                self.players[i].heart_pop_timer = (self.players[i].heart_pop_timer - dt).max(0.0);
            }

            // Players stunned in the electrocuted/zapped state cannot move or plant bombs until it ends
            if self.players[i].is_zapped() {
                self.players[i].reset_desync();
                self.players[i].corner_sliding = false;
                self.players[i].is_moving = false;
                self.players[i].walk_phase = 0.0;
                continue;
            }

            let (move_dir, want_bomb) = actions[i];
            if want_bomb {
                self.try_place_bomb(i);
            }

            if let Some(dir) = move_dir {
                if self.players[i].direction != dir {
                    self.players[i].corner_sliding = false;
                }
                // Changing direction while desynced resets other players' view back to the glitch origin
                if self.players[i].desync_active && self.players[i].desync_dir != dir {
                    self.players[i].reset_desync();
                }

                self.players[i].direction = dir;
                let moved = self.move_player_smooth(i, dir, dt);
                let spd_lvl = self.players[i].speed_level as f64;

                if moved {
                    self.players[i].reset_desync();
                    self.players[i].is_moving = true;
                    self.players[i].walk_phase += dt * (5.2 + spd_lvl * 0.75);
                } else if self.custom_rules.kick_bombs
                    && custom::try_kick_bomb_ahead(
                        i,
                        dir,
                        &self.grid,
                        &mut self.bombs,
                        &self.players,
                    )
                {
                    // [CUSTOM FEATURE] Bomb Kick: walking into a solid bomb slides it down the corridor
                    self.players[i].reset_desync();
                    self.players[i].corner_sliding = false;
                    self.players[i].is_moving = true;
                    self.players[i].walk_phase += dt * (5.2 + spd_lvl * 0.75);
                    self.custom_state.record_bomb_kicked(self.players[i].id);
                    if !self.is_preview_demo {
                        self.events.push(GameEvent::PlayBombKick);
                    }
                } else if !self.players[i].is_bot && self.is_half_tile_into_block(i, dir) {
                    // Classic Teslatron half-tile block glitch (human-only, requires precise half-tile stand):
                    // Locally stopped on your own screen against the block, while other players' views
                    // continue dead-reckoning your walk past the block until you stop or take damage.
                    if !self.players[i].desync_active {
                        self.players[i].desync_active = true;
                        self.players[i].desync_dir = dir;
                        self.players[i].remote_x = self.players[i].x;
                        self.players[i].remote_y = self.players[i].y;
                    }
                    let (dx_i, dy_i) = dir.delta();
                    let step = self.players[i].speed() * dt;
                    self.players[i].remote_x = (self.players[i].remote_x + (dx_i as f64) * step)
                        .clamp(0.0, (GRID_W - 1) as f64);
                    self.players[i].remote_y = (self.players[i].remote_y + (dy_i as f64) * step)
                        .clamp(0.0, (GRID_H - 1) as f64);
                    self.players[i].corner_sliding = false;
                    self.players[i].is_moving = true;
                    self.players[i].walk_phase += dt * (5.2 + spd_lvl * 0.75);
                } else {
                    self.players[i].reset_desync();
                    self.players[i].corner_sliding = false;
                    self.players[i].is_moving = false;
                    self.players[i].walk_phase = 0.0;
                }
            } else {
                // Stopping movement snaps other players' view right back to where the glitch started
                self.players[i].reset_desync();
                self.players[i].corner_sliding = false;
                self.players[i].is_moving = false;
                self.players[i].walk_phase = 0.0;
            }
        }

        // [CUSTOM FEATURE] Advance sliding kicked bombs smoothly before fuse/explosion checks
        if self.custom_rules.kick_bombs {
            custom::step_sliding_bombs(
                dt,
                &self.grid,
                &mut self.bombs,
                &self.explosions,
                &self.players,
            );
        }

        // 7. Update bombs & trigger detonations
        self.update_bombs(dt);

        // 8. Update explosions & damage players
        self.update_explosions(dt);

        // 9. Update power-ups, block pops, and sparks
        for pu in &mut self.powerups {
            pu.update(dt);
        }
        self.grid.update(dt);
        self.update_sparks(dt);

        // 10. Collect power-ups
        self.check_powerup_collection();

        // 11. Check victory condition
        self.check_win_condition();
    }

    fn is_tile_blocked_for(&self, tx: i32, ty: i32, player_id: u32) -> bool {
        if self.grid.is_solid(tx, ty) {
            return true;
        }
        if let Some(b) = self.bombs.iter().find(|b| !b.exploded && b.x == tx && b.y == ty) {
            if !b.can_pass(player_id) {
                return true;
            }
        }
        false
    }

    /// Advances a 1D coordinate along an exact integer tile rail (`other_tile`), stopping cleanly
    /// on exact tile centers whenever the next tile in `dir_sign` is blocked.
    fn advance_along_rail(
        &self,
        mut pos: f64,
        dir_sign: i32,
        mut rem: f64,
        other_tile: i32,
        horizontal: bool,
        player_id: u32,
    ) -> f64 {
        const EPS: f64 = 1e-6;
        let max_tile = if horizontal {
            (GRID_W - 1) as f64
        } else {
            (GRID_H - 1) as f64
        };

        for _ in 0..4 {
            if rem <= EPS {
                break;
            }
            if dir_sign > 0 {
                let cur_floor = (pos + EPS).floor() as i32;
                let next_tile = cur_floor + 1;
                let blocked = if horizontal {
                    self.is_tile_blocked_for(next_tile, other_tile, player_id)
                } else {
                    self.is_tile_blocked_for(other_tile, next_tile, player_id)
                };
                if blocked {
                    if (pos - (cur_floor as f64)).abs() <= EPS {
                        pos = cur_floor as f64;
                    }
                    break;
                }
                let dist = (next_tile as f64) - pos;
                if rem <= dist + EPS {
                    pos = (pos + rem).min(next_tile as f64);
                    break;
                } else {
                    pos = next_tile as f64;
                    rem -= dist;
                }
            } else {
                let cur_ceil = (pos - EPS).ceil() as i32;
                let next_tile = cur_ceil - 1;
                let blocked = if horizontal {
                    self.is_tile_blocked_for(next_tile, other_tile, player_id)
                } else {
                    self.is_tile_blocked_for(other_tile, next_tile, player_id)
                };
                if blocked {
                    if (pos - (cur_ceil as f64)).abs() <= EPS {
                        pos = cur_ceil as f64;
                    }
                    break;
                }
                let dist = pos - (next_tile as f64);
                if rem <= dist + EPS {
                    pos = (pos - rem).max(next_tile as f64);
                    break;
                } else {
                    pos = next_tile as f64;
                    rem -= dist;
                }
            }
        }

        pos.clamp(0.0, max_tile)
    }

    /// Classic tile-based grid-rail movement: horizontal movement travels strictly along integer
    /// rows and vertical movement along integer columns, gliding smoothly onto the nearest open
    /// rail when turning corners while preserving the precise half-tile block walk glitch.
    fn move_player_smooth(&mut self, idx: usize, dir: Direction, dt: f64) -> bool {
        const RAIL_EPS: f64 = 1e-4;
        const TURN_MULT: f64 = 1.15;

        let (dx_i, dy_i) = dir.delta();
        let pid = self.players[idx].id;
        let is_bot = self.players[idx].is_bot;
        let was_corner_sliding = self.players[idx].corner_sliding;
        let step = self.players[idx].speed() * dt;
        let prev_x = self.players[idx].x;
        let prev_y = self.players[idx].y;
        let mut x = prev_x;
        let mut y = prev_y;
        let mut sliding_now = false;

        if dx_i != 0 {
            let nearest_row = y.round();
            if (y - nearest_row).abs() <= RAIL_EPS {
                y = nearest_row;
                x = self.advance_along_rail(x, dx_i, step, nearest_row as i32, true, pid);
            } else {
                let precise_half_tile =
                    !is_bot && !was_corner_sliding && self.is_half_tile_into_block(idx, dir);
                if !precise_half_tile {
                    let cur_col = x.round() as i32;
                    let next_col = cur_col + dx_i;
                    let r_lo = y.floor() as i32;
                    let best_row = [r_lo, r_lo + 1]
                        .into_iter()
                        .filter(|&row| {
                            let off = (row as f64) - y;
                            off.abs() <= CORNER_ASSIST
                                && !self.is_tile_blocked_for(cur_col, row, pid)
                                && !self.is_tile_blocked_for(next_col, row, pid)
                        })
                        .min_by(|&a, &b| {
                            let da = ((a as f64) - y).abs();
                            let db = ((b as f64) - y).abs();
                            da.total_cmp(&db)
                        });

                    if let Some(target_row) = best_row {
                        let diff = (target_row as f64) - y;
                        let align_step = step * TURN_MULT;
                        if diff.abs() <= align_step {
                            let used = diff.abs() / TURN_MULT;
                            y = target_row as f64;
                            let rem = (step - used).max(0.0);
                            if rem > 1e-6 {
                                x = self.advance_along_rail(x, dx_i, rem, target_row, true, pid);
                            }
                        } else {
                            y += diff.signum() * align_step;
                            sliding_now = true;
                        }
                    }
                }
            }
        } else if dy_i != 0 {
            let nearest_col = x.round();
            if (x - nearest_col).abs() <= RAIL_EPS {
                x = nearest_col;
                y = self.advance_along_rail(y, dy_i, step, nearest_col as i32, false, pid);
            } else {
                let precise_half_tile =
                    !is_bot && !was_corner_sliding && self.is_half_tile_into_block(idx, dir);
                if !precise_half_tile {
                    let cur_row = y.round() as i32;
                    let next_row = cur_row + dy_i;
                    let c_lo = x.floor() as i32;
                    let best_col = [c_lo, c_lo + 1]
                        .into_iter()
                        .filter(|&col| {
                            let off = (col as f64) - x;
                            off.abs() <= CORNER_ASSIST
                                && !self.is_tile_blocked_for(col, cur_row, pid)
                                && !self.is_tile_blocked_for(col, next_row, pid)
                        })
                        .min_by(|&a, &b| {
                            let da = ((a as f64) - x).abs();
                            let db = ((b as f64) - x).abs();
                            da.total_cmp(&db)
                        });

                    if let Some(target_col) = best_col {
                        let diff = (target_col as f64) - x;
                        let align_step = step * TURN_MULT;
                        if diff.abs() <= align_step {
                            let used = diff.abs() / TURN_MULT;
                            x = target_col as f64;
                            let rem = (step - used).max(0.0);
                            if rem > 1e-6 {
                                y = self.advance_along_rail(y, dy_i, rem, target_col, false, pid);
                            }
                        } else {
                            x += diff.signum() * align_step;
                            sliding_now = true;
                        }
                    }
                }
            }
        }

        x = x.clamp(0.0, (GRID_W - 1) as f64);
        y = y.clamp(0.0, (GRID_H - 1) as f64);
        self.players[idx].x = x;
        self.players[idx].y = y;
        self.players[idx].corner_sliding = sliding_now;

        (x - prev_x).hypot(y - prev_y) > 0.0005
    }

    /// Returns true only when a human player is standing precisely on a half-tile seam along the
    /// perpendicular axis (`|0.5 - offset| <= HALF_TILE_GLITCH_TOL`) on an aligned grid rail and
    /// pushing directly into a solid block/wall ahead (triggering the classic Teslatron walk glitch).
    fn is_half_tile_into_block(&self, idx: usize, dir: Direction) -> bool {
        let p = &self.players[idx];
        if p.is_bot {
            return false;
        }
        let (dx_i, dy_i) = dir.delta();

        if dx_i != 0 {
            if (p.x - p.x.round()).abs() > 0.08 {
                return false;
            }
            let perp_offset = (p.y - p.y.round()).abs();
            if (0.5 - perp_offset) > HALF_TILE_GLITCH_TOL {
                return false;
            }
            let ahead_x = p.x.round() as i32 + dx_i;
            let r_lo = p.y.floor() as i32;
            [r_lo, r_lo + 1].into_iter().any(|ty| {
                Grid::in_bounds(ahead_x, ty)
                    && matches!(self.grid.get(ahead_x, ty), Tile::Block | Tile::Wall)
            })
        } else {
            if (p.y - p.y.round()).abs() > 0.08 {
                return false;
            }
            let perp_offset = (p.x - p.x.round()).abs();
            if (0.5 - perp_offset) > HALF_TILE_GLITCH_TOL {
                return false;
            }
            let ahead_y = p.y.round() as i32 + dy_i;
            let c_lo = p.x.floor() as i32;
            [c_lo, c_lo + 1].into_iter().any(|tx| {
                Grid::in_bounds(tx, ahead_y)
                    && matches!(self.grid.get(tx, ahead_y), Tile::Block | Tile::Wall)
            })
        }
    }

    pub fn try_place_bomb(&mut self, player_idx: usize) -> bool {
        let p = &self.players[player_idx];
        if !p.alive || p.is_zapped() || p.active_bombs >= p.max_bombs {
            return false;
        }
        let tx = p.tile_x();
        let ty = p.tile_y();
        if self.grid.is_solid(tx, ty) {
            return false;
        }
        if self.bombs.iter().any(|b| !b.exploded && b.x == tx && b.y == ty) {
            return false;
        }

        let owner_id = p.id;
        let range = p.bomb_range;
        let bomb = Bomb::new(tx, ty, owner_id, range, &self.players);
        self.bombs.push(bomb);
        self.players[player_idx].active_bombs += 1;
        // [CUSTOM FEATURE] Match telemetry for post-match awards
        self.custom_state.record_bomb_planted(owner_id);
        if !self.is_preview_demo {
            self.events.push(GameEvent::PlayBombPlant);
        }
        true
    }

    fn update_bombs(&mut self, dt: f64) {
        let mut to_detonate: Vec<usize> = Vec::new();

        for i in 0..self.bombs.len() {
            if self.bombs[i].exploded {
                continue;
            }
            let bx = self.bombs[i].x as f64;
            let by = self.bombs[i].y as f64;
            // Exceeds 0.5 + HITBOX_RADIUS so players never snag stepping off their own bomb
            self.bombs[i].pass_through_ids.retain(|&pid| {
                self.players
                    .iter()
                    .find(|p| p.id == pid)
                    .map(|p| {
                        p.alive
                            && (p.x - bx).abs() < BOMB_PASS_THROUGH_DIST
                            && (p.y - by).abs() < BOMB_PASS_THROUGH_DIST
                    })
                    .unwrap_or(false)
            });

            if let Some(ct) = self.bombs[i].chain_timer.as_mut() {
                *ct -= dt;
                if *ct <= 0.0 {
                    to_detonate.push(i);
                }
            } else {
                self.bombs[i].fuse -= dt;
                if self.bombs[i].fuse <= 0.0 {
                    to_detonate.push(i);
                }
            }
        }

        for idx in to_detonate {
            if !self.bombs[idx].exploded {
                self.bombs[idx].exploded = true;
                let bx = self.bombs[idx].x;
                let by = self.bombs[idx].y;
                let range = self.bombs[idx].range;
                let owner_id = self.bombs[idx].owner_id;
                if let Some(owner) = self.players.iter_mut().find(|p| p.id == owner_id) {
                    owner.active_bombs = owner.active_bombs.saturating_sub(1);
                }
                self.spawn_explosion(bx, by, range, owner_id);
            }
        }

        self.bombs.retain(|b| !b.exploded);
    }

    fn spawn_explosion(&mut self, bx: i32, by: i32, range: u8, owner_id: u32) {
        let explosion_id = self.next_explosion_id;
        self.next_explosion_id = self.next_explosion_id.wrapping_add(1).max(1);

        // Destroy any exposed power-up sitting directly on the bomb's center tile
        self.powerups
            .retain(|pu| !(pu.x == bx && pu.y == by && pu.origin_explosion_id != Some(explosion_id)));

        let mut tiles = vec![(bx, by)];
        let mut rays = Vec::new();
        // [CUSTOM FEATURE] Uses Hyper Loot (2x) drop probability when enabled, otherwise authentic 34%
        let drop_chance = self.custom_rules.effective_drop_chance();

        for dir in Direction::ALL {
            let (dx, dy) = dir.delta();
            let mut reach = 0;

            for i in 1..=(range as i32) {
                let nx = bx + dx * i;
                let ny = by + dy * i;
                if !Grid::in_bounds(nx, ny) {
                    break;
                }
                let t = self.grid.get(nx, ny);
                if t == Tile::Wall {
                    break;
                }
                if t == Tile::Block {
                    self.grid.destroy_block(nx, ny);
                    // [CUSTOM FEATURE] Telemetry for post-match awards
                    self.custom_state.record_block_blasted(owner_id);
                    reach = i;
                    tiles.push((nx, ny));
                    if self.rng.next_f64() < drop_chance {
                        let kind = pick_weighted_powerup(&mut self.rng);
                        if !self.powerups.iter().any(|p| p.x == nx && p.y == ny) {
                            self.powerups
                                .push(PowerUp::new(nx, ny, kind, Some(explosion_id)));
                        }
                    }
                    break;
                }

                // Trigger chain reaction on another bomb
                if let Some(other) = self
                    .bombs
                    .iter_mut()
                    .find(|b| !b.exploded && b.x == nx && b.y == ny)
                {
                    if other.trigger_chain() {
                        // [CUSTOM FEATURE] Telemetry for Chain Master award (counted once per chained bomb)
                        self.custom_state.record_chain_detonation(owner_id);
                    }
                    reach = i;
                    tiles.push((nx, ny));
                    break;
                }

                // Destroy any exposed power-up hit by this blast (including ones uncovered by earlier bombs)
                self.powerups.retain(|pu| {
                    !(pu.x == nx && pu.y == ny && pu.origin_explosion_id != Some(explosion_id))
                });

                reach = i;
                tiles.push((nx, ny));
            }

            if reach > 0 {
                rays.push(ExplosionRay {
                    dx,
                    dy,
                    vertical: dir.is_vertical(),
                    length: reach,
                });
            }
        }

        // Spawn crisp electric spark particles
        for &(tx, ty) in &tiles {
            for _ in 0..3 {
                let angle = self.rng.next_f64() * std::f64::consts::TAU;
                let speed = 1.2 + self.rng.next_f64() * 2.8;
                let life = 0.22 + self.rng.next_f64() * 0.25;
                self.sparks.push(Spark {
                    x: tx as f64 + 0.5 + (self.rng.next_f64() - 0.5) * 0.4,
                    y: ty as f64 + 0.5 + (self.rng.next_f64() - 0.5) * 0.4,
                    vx: angle.cos() * speed,
                    vy: angle.sin() * speed,
                    life,
                    max_life: 0.47,
                    size: 3.0 + self.rng.next_f64() * 3.0,
                    white: self.rng.next_f64() < 0.5,
                });
            }
        }

        let seed = self.rng.next_u32() % 10_000;
        self.explosions.push(Explosion::new(
            explosion_id,
            bx,
            by,
            owner_id,
            seed,
            tiles,
            rays,
        ));
        if !self.is_preview_demo {
            let amp = (1.4 + (range as f64) * 0.18).min(2.6);
            self.shake.trigger(0.14, amp);
            self.events.push(GameEvent::PlayExplosion(range));
        }
    }

    fn update_explosions(&mut self, dt: f64) {
        let mut vaporize_tiles: Vec<(i32, i32, u64)> = Vec::new();
        let mut damage_hits: Vec<(usize, u32)> = Vec::new();

        for ex in &mut self.explosions {
            ex.timer -= dt;
            if ex.timer > ex.duration * 0.18 {
                for &(tx, ty) in &ex.tiles {
                    vaporize_tiles.push((tx, ty, ex.id));
                    for (i, p) in self.players.iter().enumerate() {
                        if !p.alive || ex.hit_player_ids.contains(&p.id) {
                            continue;
                        }
                        if (p.x - tx as f64).abs() < 0.46 && (p.y - ty as f64).abs() < 0.46 {
                            ex.hit_player_ids.push(p.id);
                            damage_hits.push((i, ex.owner_id));
                        }
                    }
                }
            }
        }
        self.explosions.retain(|ex| ex.timer > 0.0);

        for (tx, ty, ex_id) in vaporize_tiles {
            // Vaporize any power-up touching an active energy beam from any other explosion
            self.powerups
                .retain(|pu| !(pu.x == tx && pu.y == ty && pu.origin_explosion_id != Some(ex_id)));
        }

        for (victim_idx, owner_id) in damage_hits {
            self.apply_damage(victim_idx, Some(owner_id));
        }
    }

    fn apply_damage(&mut self, victim_idx: usize, attacker_id: Option<u32>) {
        if !self.players[victim_idx].alive {
            return;
        }
        // Taking damage immediately snaps other players' view back to the true local position
        // and freezes (or resets) the player in the electrocuted (zapped) stun state.
        // No post-hit invulnerability shield: any separate explosion can hit again and reset stun.
        self.players[victim_idx].reset_desync();
        self.players[victim_idx].corner_sliding = false;
        self.players[victim_idx].is_moving = false;
        self.players[victim_idx].walk_phase = 0.0;
        self.players[victim_idx].lives = self.players[victim_idx].lives.saturating_sub(1);
        self.players[victim_idx].hurt_flash = HURT_ZAP_DURATION;
        self.players[victim_idx].heart_pop_timer = 0.42;

        if self.players[victim_idx].lives == 0 {
            let vx = self.players[victim_idx].x;
            let vy = self.players[victim_idx].y;
            let vid = self.players[victim_idx].id;
            let vname = self.players[victim_idx].name.clone();
            self.players[victim_idx].alive = false;
            self.players[victim_idx].death_pos = Some((vx, vy));
            self.players[victim_idx].death_elapsed = 0.0;

            let mut attacker_name = None;
            let mut attacker_bot_idx = None;
            let mut killer_for_callout = None;
            if let Some(aid) = attacker_id {
                if aid != vid {
                    if let Some((aidx, att)) = self
                        .players
                        .iter_mut()
                        .enumerate()
                        .find(|(_, p)| p.id == aid)
                    {
                        att.eliminations += 1;
                        attacker_name = Some(att.name.clone());
                        killer_for_callout = Some(aid);
                        if att.is_bot && att.alive {
                            attacker_bot_idx = Some(aidx);
                        }
                    }
                }
            }

            if !self.is_preview_demo {
                self.shake.trigger(0.16, 2.2);
                self.events.push(GameEvent::PlayElimination);
                let msg = match attacker_name.as_deref() {
                    Some(aname) => format!("{vname} was eliminated by {aname}!"),
                    None => format!("{vname} was eliminated!"),
                };
                self.push_arena_feed(msg.clone());
                self.events.push(GameEvent::SystemLog(msg));

                // [CUSTOM FEATURE] First Blood / Double KO / Mega KO arcade callouts
                if self.custom_state.on_elimination(
                    killer_for_callout,
                    attacker_name.as_deref(),
                    &vname,
                    self.custom_rules.arcade_polish,
                ) {
                    self.events.push(GameEvent::PlayCallout);
                }

                // [CUSTOM FEATURE] Rate-limited bot speech bubble banter on KO
                if self.custom_rules.arcade_polish {
                    if let Some(aidx) = attacker_bot_idx {
                        if let Some(q) = self
                            .custom_state
                            .maybe_bot_banter(BotBanterKind::ScoredKo, &mut self.rng)
                        {
                            self.say_as_player_idx(aidx, q, 2.2);
                        }
                    }
                }
            }
            self.events.push(GameEvent::RosterChanged);
        } else {
            if !self.is_preview_demo {
                self.events.push(GameEvent::PlayDamage);
                // [CUSTOM FEATURE] Rate-limited bot speech bubble banter when zapped
                if self.custom_rules.arcade_polish && self.players[victim_idx].is_bot {
                    if let Some(q) = self
                        .custom_state
                        .maybe_bot_banter(BotBanterKind::TookDamage, &mut self.rng)
                    {
                        self.say_as_player_idx(victim_idx, q, 1.8);
                    }
                }
            }
            self.events.push(GameEvent::RosterChanged);
        }
    }

    fn check_powerup_collection(&mut self) {
        let mut collected_any = false;
        let mut i = self.powerups.len();
        while i > 0 {
            i -= 1;
            let px = self.powerups[i].x as f64;
            let py = self.powerups[i].y as f64;
            let kind = self.powerups[i].kind;
            // Award contested power-ups to the closest player rather than lowest seat index
            let picked_by = self
                .players
                .iter()
                .enumerate()
                .filter(|(_, p)| p.alive && (p.x - px).abs() < 0.48 && (p.y - py).abs() < 0.48)
                .min_by(|(_, a), (_, b)| {
                    let da = (a.x - px).hypot(a.y - py);
                    let db = (b.x - px).hypot(b.y - py);
                    da.total_cmp(&db)
                })
                .map(|(idx, _)| idx);

            if let Some(pi) = picked_by {
                self.players[pi].collect_powerup(kind);
                // [CUSTOM FEATURE] Telemetry for Loot Hunter post-match award
                self.custom_state.record_powerup(self.players[pi].id);
                self.powerups.remove(i);
                collected_any = true;
                if !self.is_preview_demo && self.players[pi].local_player_index.is_some() {
                    self.events.push(GameEvent::PlayPowerUp(kind));
                }
            }
        }
        if collected_any {
            self.events.push(GameEvent::RosterChanged);
        }
    }

    fn check_win_condition(&mut self) {
        let alive: Vec<usize> = self
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.alive)
            .map(|(i, _)| i)
            .collect();
        if alive.len() <= 1 {
            self.finish_match(alive.first().copied());
        }
    }

    fn resolve_time_up(&mut self) {
        let mut alive: Vec<usize> = self
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.alive)
            .map(|(i, _)| i)
            .collect();
        if alive.is_empty() {
            self.finish_match(None);
            return;
        }
        alive.sort_by(|&a, &b| {
            self.players[b]
                .lives
                .cmp(&self.players[a].lives)
                .then(self.players[b].eliminations.cmp(&self.players[a].eliminations))
        });
        if alive.len() >= 2
            && self.players[alive[0]].lives == self.players[alive[1]].lives
            && self.players[alive[0]].eliminations == self.players[alive[1]].eliminations
        {
            self.finish_match(None);
        } else {
            self.finish_match(Some(alive[0]));
        }
    }

    fn finish_match(&mut self, winner_idx: Option<usize>) {
        if self.phase == GamePhase::Finished {
            return;
        }
        self.phase = GamePhase::Finished;
        self.demo_restart_timer = 2.5;

        if let Some(wi) = winner_idx {
            let wid = self.players[wi].id;
            let wname = self.players[wi].name.clone();
            self.winner_id = Some(wid);
            self.winner_message = format!("{wname} wins!");
            if !self.is_preview_demo {
                // [CUSTOM FEATURE] Bot victory speech bubble banter
                if self.custom_rules.arcade_polish && self.players[wi].is_bot {
                    if let Some(q) = self
                        .custom_state
                        .maybe_bot_banter(BotBanterKind::Victory, &mut self.rng)
                    {
                        self.say_as_player_idx(wi, q, 4.0);
                    }
                }
                self.events.push(GameEvent::PlayVictory);
                self.events
                    .push(GameEvent::SystemLog(format!("{wname} wins the match!")));
            }
        } else {
            self.winner_id = None;
            self.winner_message = "Draw!".into();
            if !self.is_preview_demo {
                self.events
                    .push(GameEvent::SystemLog("Match ended in a draw!".into()));
            }
        }

        if !self.is_preview_demo {
            let p1 = self.players.iter().find(|p| p.local_player_index == Some(0));
            let p1_won = p1.map(|p| self.winner_id == Some(p.id)).unwrap_or(false);
            let p1_elims = p1.map(|p| p.eliminations).unwrap_or(0);
            // [CUSTOM FEATURE] Compute Post-Match Award label from match telemetry
            let p1_award = if self.custom_rules.arcade_polish {
                p1.map(|p| self.custom_state.player_award_label(p.id, p1_won))
            } else {
                None
            };
            self.events.push(GameEvent::MatchEnded {
                p1_won,
                p1_eliminations: p1_elims,
                p1_award,
            });
        }
    }

    fn update_sparks(&mut self, dt: f64) {
        for s in &mut self.sparks {
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.vx *= 0.92;
            s.vy *= 0.92;
            s.life -= dt;
        }
        self.sparks.retain(|s| s.life > 0.0);
    }
}

fn pick_weighted_powerup(rng: &mut Rng) -> PowerUpType {
    let roll = rng.next_f64() * 100.0;
    if roll < 34.0 {
        PowerUpType::Bomb
    } else if roll < 69.0 {
        PowerUpType::Lightning
    } else if roll < 94.0 {
        PowerUpType::Boot
    } else {
        PowerUpType::Heart
    }
}

fn build_spiral_order() -> Vec<(i32, i32)> {
    let mut order = Vec::with_capacity(GRID_W * GRID_H);
    let mut top = 0i32;
    let mut bottom = (GRID_H as i32) - 1;
    let mut left = 0i32;
    let mut right = (GRID_W as i32) - 1;
    while top <= bottom && left <= right {
        for x in left..=right {
            order.push((x, top));
        }
        top += 1;
        for y in top..=bottom {
            order.push((right, y));
        }
        right -= 1;
        if top <= bottom {
            for x in (left..=right).rev() {
                order.push((x, bottom));
            }
            bottom -= 1;
        }
        if left <= right {
            for y in (top..=bottom).rev() {
                order.push((left, y));
            }
            left += 1;
        }
    }
    order
}

pub fn demo_seats() -> Vec<SeatConfig> {
    (0..4)
        .map(|i| SeatConfig {
            id: 100 + i as u32,
            name: format!("Bot {}", i + 1),
            is_bot: true,
            is_host: false,
            local_player_index: None,
            difficulty: Difficulty::ALL[i % Difficulty::ALL.len()],
            suit: default_seat_suit(i),
            face: bot_face_preset(i),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_four_maps_have_exact_wall_layouts_and_safe_spawns() {
        for map_id in MapId::ALL {
            let mut rng = Rng::from_seed(42);
            let grid = Grid::generate(map_id, &mut rng);
            // All 5 spawn points must be floor
            for sp in SPAWN_POINTS {
                assert_eq!(grid.get(sp.x, sp.y), Tile::Floor, "spawn blocked on {:?}", map_id);
            }
        }

        // One Passage chicane verification
        assert!(MapId::OnePassage.is_wall(6, 0));
        assert!(MapId::OnePassage.is_wall(7, 4));
        assert!(MapId::OnePassage.is_wall(5, 6));
        assert!(!MapId::OnePassage.is_wall(6, 4));
        assert!(!MapId::OnePassage.is_wall(6, 5));
        assert!(!MapId::OnePassage.is_wall(6, 6));

        // Hearts preset power-ups
        let hearts = MapId::Hearts.preset_powerups();
        assert_eq!(hearts.len(), 2);
        assert_eq!(hearts[0], (6, 2, PowerUpType::Heart));
        assert_eq!(hearts[1], (6, 8, PowerUpType::Heart));
    }

    #[test]
    fn bot_match_simulates_smoothly_with_explosions_and_eliminations() {
        let seats = demo_seats();
        let mut game = Game::new(MapId::Hearts, &seats, true, true, Some(777));
        assert_eq!(game.powerups.len(), 2);

        let idle = PlayerInputState::default();
        let mut saw_explosion = false;
        for _ in 0..900 {
            game.step(1.0 / 60.0, idle, idle);
            if !game.explosions.is_empty() {
                saw_explosion = true;
            }
        }
        assert!(saw_explosion, "bots should plant and detonate bombs");
    }

    #[test]
    fn bomb_chain_reaction_detonates_adjacent_bomb() {
        let mut seats = demo_seats();
        for s in &mut seats {
            s.is_bot = false;
        }
        let mut game = Game::new(MapId::Standard, &seats, true, false, Some(123));
        game.players[0].x = 0.0;
        game.players[0].y = 0.0;
        game.players[0].max_bombs = 2;
        assert!(game.try_place_bomb(0));
        game.players[0].x = 1.0;
        assert!(game.try_place_bomb(0));
        assert_eq!(game.bombs.len(), 2);

        // Advance until first bomb explodes; second should chain-detonate shortly after
        game.bombs[0].fuse = 0.01;
        game.bombs[1].fuse = 2.0;
        let idle = PlayerInputState::default();
        for _ in 0..10 {
            game.step(1.0 / 60.0, idle, idle);
        }
        assert!(game.bombs.is_empty(), "second bomb should have chain-detonated");
    }

    #[test]
    fn half_tile_block_glitch_walks_remotely_and_resets_on_stop_or_damage() {
        let mut seats = demo_seats();
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        // Keep opponent bots far away and idle
        seats.truncate(2);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);

        let mut game = Game::new(MapId::Standard, &seats, true, false, Some(42));
        // Clear around (1, 0) and place a destructible block directly ahead at (2, 0) & (2, 1)
        game.grid.set(1, 0, Tile::Floor);
        game.grid.set(1, 1, Tile::Floor);
        game.grid.set(2, 0, Tile::Block);
        game.grid.set(2, 1, Tile::Block);
        game.grid.set(3, 0, Tile::Floor);

        // Position player 1 precisely on the half-tile Y seam (0.50) on exact rail x=1.0 against the block
        game.players[0].x = 1.0;
        game.players[0].y = 0.50;
        game.players[0].reset_desync();
        let start_x = game.players[0].x;
        let start_y = game.players[0].y;

        let walk_right = PlayerInputState {
            move_dir: Some(Direction::Right),
            plant_bomb: false,
        };
        let idle = PlayerInputState::default();

        // Hold Right for 0.5s: locally stopped on own screen, but other players see player walk past the block!
        for _ in 0..30 {
            game.step(1.0 / 60.0, walk_right, idle);
        }
        assert!((game.players[0].x - start_x).abs() < 0.01, "local X must stay stopped against block");
        assert!((game.players[0].y - start_y).abs() < 0.01, "local Y must stay stopped on half-tile");
        assert!(game.players[0].desync_active, "half-tile block walk glitch should activate");
        let (rx, _ry) = game.players[0].perceived_pos();
        assert!(rx > 2.5, "other players should see robot walk past the block (got {rx})");

        // Stop walking: other players' view must immediately reset back to where the glitch started
        game.step(1.0 / 60.0, idle, idle);
        assert!(!game.players[0].desync_active);
        let (rx_reset, ry_reset) = game.players[0].perceived_pos();
        assert!((rx_reset - start_x).abs() < 0.01);
        assert!((ry_reset - start_y).abs() < 0.01);

        // Re-trigger glitch, then take damage: must also snap back to glitch origin & start heart pop
        for _ in 0..30 {
            game.step(1.0 / 60.0, walk_right, idle);
        }
        assert!(game.players[0].desync_active);
        assert!(game.players[0].perceived_pos().0 > 2.5);

        game.apply_damage(0, Some(999));
        assert!(!game.players[0].desync_active, "taking damage must reset half-tile glitch");
        assert!(game.players[0].heart_pop_timer > 0.0, "taking damage should trigger heart shrink pop");
        let (rx_dmg, ry_dmg) = game.players[0].perceived_pos();
        assert!((rx_dmg - start_x).abs() < 0.01);
        assert!((ry_dmg - start_y).abs() < 0.01);
    }

    #[test]
    fn zapped_player_cannot_move_or_plant_bombs_until_zap_ends() {
        let mut seats = demo_seats();
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);
        seats.truncate(2);

        let mut game = Game::new(MapId::OnePassage, &seats, false, false, Some(11));
        game.phase = GamePhase::Playing;
        for x in 0..=4 {
            game.grid.set(x, 0, Tile::Floor);
        }
        game.players[0].x = 1.0;
        game.players[0].y = 0.0;
        game.apply_damage(0, Some(999));
        assert!(game.players[0].is_zapped());

        let walk_and_bomb = PlayerInputState {
            move_dir: Some(Direction::Right),
            plant_bomb: true,
        };
        let idle = PlayerInputState::default();

        // While zapped (first 0.50s < HURT_ZAP_DURATION), player must remain completely frozen
        for _ in 0..30 {
            game.step(1.0 / 60.0, walk_and_bomb, idle);
            assert!(game.players[0].is_zapped());
            assert!(
                (game.players[0].x - 1.0).abs() < 1e-6 && game.players[0].y.abs() < 1e-6,
                "zapped player must not move"
            );
            assert!(game.bombs.is_empty(), "zapped player must not plant bombs");
            assert!(!game.players[0].is_moving);
        }

        // Once HURT_ZAP_DURATION elapses, player regains normal movement & bomb planting
        for _ in 0..20 {
            game.step(1.0 / 60.0, walk_and_bomb, idle);
        }
        assert!(!game.players[0].is_zapped());
        assert!(game.players[0].x > 1.3, "player should move freely once zap ends");
        assert!(!game.bombs.is_empty(), "player should be able to plant bombs once zap ends");
    }

    #[test]
    fn corner_sliding_walks_around_corners_smoothly_without_glitch_shadow() {
        let mut seats = demo_seats();
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);
        seats.truncate(2);

        let walk_right = PlayerInputState {
            move_dir: Some(Direction::Right),
            plant_bomb: false,
        };
        let idle = PlayerInputState::default();

        // Test turning right around corner wall (1, 1) into open lane (1, 0) from BOTH sides of 0.50:
        // 0.40 (open-lane side) and 0.62 (slightly past seam on wall side)
        for &start_y in &[0.40_f64, 0.62_f64] {
            let mut game = Game::new(MapId::Standard, &seats, false, false, Some(22));
            game.phase = GamePhase::Playing;
            game.grid.set(0, 0, Tile::Floor);
            game.grid.set(0, 1, Tile::Floor);
            game.grid.set(1, 0, Tile::Floor);
            game.grid.set(2, 0, Tile::Floor);
            game.grid.set(1, 1, Tile::Wall);
            game.players[0].x = 0.0;
            game.players[0].y = start_y;
            game.players[0].reset_desync();

            for _ in 0..35 {
                game.step(1.0 / 60.0, walk_right, idle);
                assert!(
                    !game.players[0].desync_active,
                    "normal corner sliding from y={start_y} must never show desync shadow"
                );
            }
            assert!(
                game.players[0].x > 1.0 && game.players[0].y.abs() < 1e-4,
                "player starting at y={start_y} should glide onto exact row 0 and enter (1,0), got ({:.3}, {:.3})",
                game.players[0].x,
                game.players[0].y
            );
        }
    }

    #[test]
    fn tile_rail_movement_locks_to_grid_even_in_open_plazas() {
        let mut seats = demo_seats();
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);
        seats.truncate(2);

        let mut game = Game::new(MapId::Standard, &seats, false, false, Some(44));
        game.phase = GamePhase::Playing;
        for y in 0..3 {
            for x in 0..3 {
                game.grid.set(x, y, Tile::Floor);
            }
        }
        // Start mid-step horizontally at (0.35, 0.0) in a wide-open 3x3 plaza and press Down
        game.players[0].x = 0.35;
        game.players[0].y = 0.0;
        let walk_down = PlayerInputState {
            move_dir: Some(Direction::Down),
            plant_bomb: false,
        };
        let idle = PlayerInputState::default();

        for _ in 0..25 {
            game.step(1.0 / 60.0, walk_down, idle);
            // Must never travel vertically while off-rail (x must be exact integer whenever y > 0)
            if game.players[0].y > 1e-4 {
                assert!(
                    (game.players[0].x - game.players[0].x.round()).abs() < 1e-4,
                    "vertical travel must stay strictly locked to an integer column, got ({:.3}, {:.3})",
                    game.players[0].x,
                    game.players[0].y
                );
            }
        }
        assert!((game.players[0].x - 0.0).abs() < 1e-4);
        assert!(game.players[0].y > 0.8);
    }

    #[test]
    fn half_tile_glitch_requires_precise_alignment_and_human_player() {
        let mut seats = demo_seats();
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = true;
        seats[1].local_player_index = None;
        seats.truncate(2);

        let walk_right = PlayerInputState {
            move_dir: Some(Direction::Right),
            plant_bomb: false,
        };
        let idle = PlayerInputState::default();

        // 1. Precise half-tile (y = 0.50) at a corner (1,0)=Floor, (1,1)=Wall triggers glitch cleanly
        let mut game = Game::new(MapId::Standard, &seats, false, false, Some(33));
        game.phase = GamePhase::Playing;
        game.grid.set(0, 0, Tile::Floor);
        game.grid.set(0, 1, Tile::Floor);
        game.grid.set(1, 0, Tile::Floor);
        game.grid.set(1, 1, Tile::Wall);
        game.players[0].x = 0.0;
        game.players[0].y = 0.50;
        game.players[0].reset_desync();
        for _ in 0..20 {
            game.step(1.0 / 60.0, walk_right, idle);
        }
        assert!(game.players[0].desync_active, "precise y=0.50 on corner should trigger glitch");
        assert!(game.players[0].x.abs() < 1e-4);
        assert!(game.players[0].perceived_pos().0 > 1.0);

        // 2. Pushing dead-center into a wall (y = 1.0) stops dead-center on tile (0,1) with NO shadow
        game.players[0].x = 0.0;
        game.players[0].y = 1.0;
        game.players[0].reset_desync();
        for _ in 0..20 {
            game.step(1.0 / 60.0, walk_right, idle);
            assert!(
                !game.players[0].desync_active,
                "pushing dead-center into wall must never show shadow"
            );
        }
        assert!(
            game.players[0].x.abs() < 1e-4,
            "robot should stop dead-center on tile (0,1) against wall (got x={:.3})",
            game.players[0].x
        );

        // 3. Bots must never trigger the half-tile desync shadow
        game.players[1].x = 0.0;
        game.players[1].y = 0.50;
        game.players[1].reset_desync();
        assert!(!game.is_half_tile_into_block(1, Direction::Right));
    }

    #[test]
    fn sudden_death_crushed_bomb_refunds_active_bomb_slot() {
        let mut seats = demo_seats();
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);
        seats.truncate(2);

        let mut game = Game::new(MapId::Standard, &seats, false, true, Some(99));
        game.phase = GamePhase::Playing;
        game.time_remaining = 29.0;
        // Place bomb on the very first sudden death spiral tile (0, 0)
        game.players[0].x = 0.0;
        game.players[0].y = 0.0;
        assert!(game.try_place_bomb(0));
        assert_eq!(game.players[0].active_bombs, 1);

        // Move player 0 away so sudden death crushes only the bomb, not the player
        game.players[0].x = 2.0;
        game.players[0].y = 0.0;
        let idle = PlayerInputState::default();
        for _ in 0..80 {
            game.step(1.0 / 60.0, idle, idle);
        }

        assert_eq!(game.grid.get(0, 0), Tile::Wall);
        assert!(game.bombs.is_empty());
        assert_eq!(game.players[0].active_bombs, 0, "crushed bomb must refund active_bombs");
    }

    #[test]
    fn sudden_death_finishes_closing_before_time_expires_on_all_maps() {
        let mut seats = demo_seats();
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);
        seats.truncate(2);
        let idle = PlayerInputState::default();

        for map in MapId::ALL {
            let mut game = Game::new(map, &seats, false, true, Some(123));
            game.phase = GamePhase::Playing;
            game.time_remaining = 30.0;
            // Keep both players safely inside the final 3x3 center box so the match stays running
            game.players[0].x = 6.0;
            game.players[0].y = 5.0;
            game.players[1].x = 5.0;
            game.players[1].y = 5.0;

            // Simulate 27 seconds (leaving 3s still on the clock)
            for _ in 0..(27 * 60) {
                game.step(1.0 / 60.0, idle, idle);
            }

            assert!(
                game.sudden_death.is_finished(),
                "{map:?}: Sudden Death should finish closing before time expires (time_remaining={:.2})",
                game.time_remaining
            );
            assert!(
                game.time_remaining > 2.0,
                "{map:?}: Sudden Death should leave time for the final center showdown"
            );
        }
    }

    #[test]
    fn powerup_destroyed_by_any_subsequent_or_center_explosion() {
        let mut seats = demo_seats();
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);
        seats.truncate(2);

        let mut game = Game::new(MapId::Standard, &seats, false, false, Some(7));
        game.phase = GamePhase::Playing;
        game.powerups.clear();
        // Clear a clean lane on row 0: (2,0) .. (6,0)
        for x in 2..=6 {
            game.grid.set(x, 0, Tile::Floor);
        }
        // Place a destructible block at (4,0), force drop by setting custom_rules.hyper_loot
        // or spawning directly via explosion_id test:
        game.grid.set(4, 0, Tile::Block);
        // Trigger explosion #1 at (3,0) -> breaks block at (4,0)
        game.spawn_explosion(3, 0, 2, 1);
        let first_ex_id = game.explosions.last().unwrap().id;
        // Ensure a freshly uncovered power-up exists at (4,0) tied to explosion #1
        game.powerups.clear();
        game.powerups
            .push(PowerUp::new(4, 0, PowerUpType::Lightning, Some(first_ex_id)));

        // Stepping while explosion #1 is still burning must NOT destroy the item it just uncovered
        let idle = PlayerInputState::default();
        game.step(0.05, idle, idle);
        assert_eq!(
            game.powerups.len(),
            1,
            "item must survive the single blast that uncovered its block"
        );

        // Immediately (0.05s later — far under old 0.65s timer!) explosion #2 hits (4,0) -> MUST destroy it!
        game.spawn_explosion(5, 0, 2, 2);
        assert!(
            game.powerups.is_empty(),
            "a second explosion hitting a freshly uncovered item must immediately remove it"
        );

        // Also verify a bomb exploding directly on a tile containing an item removes it
        game.powerups
            .push(PowerUp::new(6, 0, PowerUpType::Heart, None));
        game.spawn_explosion(6, 0, 2, 1);
        assert!(
            game.powerups.is_empty(),
            "explosion center tile must destroy any power-up sitting on it"
        );
    }

    #[test]
    fn time_up_tiebreaker_honors_eliminations() {
        let mut seats = demo_seats();
        seats.truncate(2);
        let mut game = Game::new(MapId::Standard, &seats, true, false, Some(7));
        game.players[0].lives = 2;
        game.players[0].eliminations = 3;
        game.players[1].lives = 2;
        game.players[1].eliminations = 1;

        game.resolve_time_up();
        assert_eq!(game.winner_id, Some(game.players[0].id));
    }

    #[test]
    fn bot_ai_walks_smoothly_without_rapid_oscillation() {
        let seats = demo_seats();
        let idle = PlayerInputState::default();
        let dt = 1.0 / 60.0;

        for map in MapId::ALL {
            let mut game = Game::new(map, &seats, false, true, Some(2026));
            game.phase = GamePhase::Playing;

            let n = game.players.len();
            let mut last_dir: Vec<Option<Direction>> = vec![None; n];
            let mut time_in_dir: Vec<f64> = vec![0.0; n];
            let mut rapid_reversals: Vec<u32> = vec![0; n];
            let mut tile_history: Vec<Vec<(i32, i32)>> = vec![Vec::new(); n];
            let mut abab_loops: Vec<u32> = vec![0; n];
            let mut total_bombs_planted: u32 = 0;

            for _ in 0..1500 {
                if game.phase != GamePhase::Playing {
                    break;
                }
                let prev_bombs = game.bombs.len();
                game.step(dt, idle, idle);
                if game.bombs.len() > prev_bombs {
                    total_bombs_planted += (game.bombs.len() - prev_bombs) as u32;
                }
                for (i, p) in game.players.iter().enumerate() {
                    if !p.alive {
                        continue;
                    }
                    let tile = (p.tile_x(), p.tile_y());
                    if tile_history[i].last().copied() != Some(tile) {
                        tile_history[i].push(tile);
                        let len = tile_history[i].len();
                        if len >= 4
                            && tile_history[i][len - 1] == tile_history[i][len - 3]
                            && tile_history[i][len - 2] == tile_history[i][len - 4]
                        {
                            abab_loops[i] += 1;
                        }
                    }

                    if !p.is_moving {
                        last_dir[i] = None;
                        time_in_dir[i] = 0.0;
                        continue;
                    }
                    if let Some(prev) = last_dir[i] {
                        if prev == p.direction {
                            time_in_dir[i] += dt;
                        } else {
                            if prev.opposite() == p.direction && time_in_dir[i] < 0.25 {
                                rapid_reversals[i] += 1;
                            }
                            last_dir[i] = Some(p.direction);
                            time_in_dir[i] = dt;
                        }
                    } else {
                        last_dir[i] = Some(p.direction);
                        time_in_dir[i] = dt;
                    }
                }
            }

            assert!(
                total_bombs_planted >= 5,
                "{map:?}: bots should remain active and plant bombs, got {total_bombs_planted}"
            );
            for i in 0..n {
                assert!(
                    rapid_reversals[i] <= 3,
                    "{map:?}: bot {i} had {} rapid 180-degree reversals in 25s",
                    rapid_reversals[i]
                );
                assert!(
                    abab_loops[i] <= 4,
                    "{map:?}: bot {i} paced in A-B-A-B loops {} times in 25s",
                    abab_loops[i]
                );
            }
        }
    }

    #[test]
    fn master_bot_dodges_sudden_death_and_outperforms_easy_bot() {
        // 1. Sudden Death lookahead: a Master bot on the outer ring proactively moves inward
        let mut seats = demo_seats();
        seats.truncate(2);
        seats[0].difficulty = Difficulty::Master;
        seats[1].difficulty = Difficulty::Easy;

        let mut sd_game = Game::new(MapId::OnePassage, &seats, false, true, Some(77));
        sd_game.phase = GamePhase::Playing;
        sd_game.time_remaining = 29.5;
        // Clear inner floor around (0, 0) so the Master bot can freely migrate inward
        for y in 0..3 {
            for x in 0..3 {
                if sd_game.grid.get(x, y) == Tile::Block {
                    sd_game.grid.set(x, y, Tile::Floor);
                }
            }
        }
        sd_game.players[0].x = 0.0;
        sd_game.players[0].y = 0.0;
        let idle = PlayerInputState::default();
        for _ in 0..90 {
            sd_game.step(1.0 / 60.0, idle, idle);
        }
        assert!(
            sd_game.players[0].alive,
            "Master bot should proactively evacuate Sudden Death outer spiral tile (0,0)"
        );
        assert!(
            (sd_game.players[0].tile_x(), sd_game.players[0].tile_y()) != (0, 0),
            "Master bot should move off imminent Sudden Death tile (0,0)"
        );

        // 2. Multi-match head-to-head benchmark: Master vs Easy across several seeds
        let mut master_score = 0i32;
        let mut easy_score = 0i32;
        for seed in [11u32, 22, 33, 44, 55, 66] {
            let mut game = Game::new(MapId::Standard, &seats, false, true, Some(seed));
            game.phase = GamePhase::Playing;
            for _ in 0..3600 {
                if game.phase != GamePhase::Playing {
                    break;
                }
                game.step(1.0 / 60.0, idle, idle);
            }
            let p_master = &game.players[0];
            let p_easy = &game.players[1];
            master_score += (p_master.lives as i32) * 2
                + (p_master.eliminations as i32) * 3
                + (p_master.max_bombs + p_master.bomb_range + p_master.speed_level) as i32;
            easy_score += (p_easy.lives as i32) * 2
                + (p_easy.eliminations as i32) * 3
                + (p_easy.max_bombs + p_easy.bomb_range + p_easy.speed_level) as i32;
        }
        assert!(
            master_score > easy_score,
            "Lv.4 Master ({master_score}) should outperform Lv.1 Easy ({easy_score}) across matches"
        );
    }

    #[test]
    fn custom_bomb_kick_and_mega_start_work_cleanly() {
        let mut seats = demo_seats();
        seats.truncate(2);
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);

        let mut cfg = MatchConfig::standard(MapId::OnePassage);
        cfg.seed = Some(123);
        cfg.custom_rules = CustomRules {
            kick_bombs: true,
            hyper_loot: true,
            mega_start: true,
            arcade_polish: true,
        };
        let mut game = Game::from_config(cfg, &seats);
        game.phase = GamePhase::Playing;

        // Verify Mega Start loadout applied cleanly
        assert_eq!(game.players[0].max_bombs, 3);
        assert_eq!(game.players[0].bomb_range, 4);
        assert_eq!(game.players[0].speed_level, 3);

        // Clear a straight horizontal lane y=0, x=0..6 ending in a Wall at (6,0)
        for x in 0..6 {
            game.grid.set(x, 0, Tile::Floor);
        }
        game.grid.set(6, 0, Tile::Wall);
        game.players[0].x = 0.0;
        game.players[0].y = 0.0;
        game.players[1].x = 12.0;
        game.players[1].y = 10.0;

        // Place a solid bomb at (1, 0) ahead of player 0
        let mut bomb = Bomb::new(1, 0, 999, 2, &[]);
        bomb.pass_through_ids.clear();
        game.bombs.push(bomb);

        // Walk right into the bomb -> kicks it sliding smoothly across the corridor until wall at (6,0)
        let walk_right = PlayerInputState {
            move_dir: Some(Direction::Right),
            plant_bomb: false,
        };
        let idle = PlayerInputState::default();
        // Walk until colliding & kicking the bomb at (1, 0)
        for _ in 0..25 {
            game.step(1.0 / 60.0, walk_right, idle);
        }
        assert!(
            game.bombs[0].custom_slide.is_some() || game.bombs[0].x > 1,
            "Bomb Kick should launch the bomb rightward"
        );
        // Let the kicked bomb finish sliding to the tile before the wall (5, 0)
        for _ in 0..60 {
            game.step(1.0 / 60.0, idle, idle);
        }
        assert_eq!(game.bombs[0].x, 5, "kicked bomb should stop cleanly against wall at x=6");
        assert_eq!(game.bombs[0].y, 0);
        assert!(game.bombs[0].custom_slide.is_none());
    }

    #[test]
    fn sudden_death_crush_ends_match_before_remaining_tick_damage() {
        let mut seats = demo_seats();
        seats.truncate(2);
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);

        let mut cfg = MatchConfig::standard(MapId::OnePassage);
        cfg.seed = Some(77);
        cfg.sudden_death_enabled = true;
        let mut game = Game::from_config(cfg, &seats);
        game.phase = GamePhase::Playing;

        // Put P0 on a safe center tile with a lethal bomb about to detonate on the exact same tick
        game.grid.set(6, 5, Tile::Floor);
        game.players[0].x = 6.0;
        game.players[0].y = 5.0;
        game.players[0].lives = 1;
        let mut lethal_bomb = Bomb::new(6, 5, game.players[1].id, 2, &[]);
        lethal_bomb.fuse = 0.001;
        game.bombs.push(lethal_bomb);

        // Put P1 on the first Sudden Death spiral tile (0, 0) right as Sudden Death drops its wall
        game.grid.set(0, 0, Tile::Floor);
        game.players[1].x = 0.0;
        game.players[1].y = 0.0;
        game.sudden_death.active = true;
        game.sudden_death.block_timer = 0.01;

        let idle = PlayerInputState::default();
        game.step(0.05, idle, idle);

        assert_eq!(
            game.phase,
            GamePhase::Finished,
            "Sudden Death crush should end the match immediately"
        );
        assert_eq!(game.winner_id, Some(game.players[0].id));
        assert!(
            game.players[0].alive && game.players[0].lives == 1,
            "Winner should not take bomb damage later in the same tick after Sudden Death decided the match"
        );
    }

    #[test]
    fn bomb_trigger_chain_is_idempotent() {
        let mut b = Bomb::new(3, 3, 0, 2, &[]);
        assert!(b.trigger_chain(), "first chain trigger should arm timer");
        assert!(
            !b.trigger_chain(),
            "subsequent chain triggers on the same bomb must return false"
        );
        b.exploded = true;
        b.chain_timer = None;
        assert!(!b.trigger_chain(), "exploded bomb must not trigger chain");
    }

    #[test]
    fn danger_map_handles_out_of_bounds_safely() {
        let mut rng = Rng::from_seed(1);
        let grid = Grid::generate(MapId::OnePassage, &mut rng);
        let dm = DangerMap::build(&grid, &[], &[]);
        for &(x, y) in &[(-1, 0), (0, -5), (GRID_W as i32, 0), (0, GRID_H as i32), (-99, 99)] {
            assert_eq!(dm.time_at(x, y), 0.0);
            assert!(!dm.is_fire(x, y));
        }
    }

    #[test]
    fn sliding_bomb_never_tunnels_on_large_dt() {
        let mut rng = Rng::from_seed(2);
        let mut grid = Grid::generate(MapId::OnePassage, &mut rng);
        for x in 0..4 {
            grid.set(x, 0, Tile::Floor);
        }
        grid.set(4, 0, Tile::Wall);
        let mut bomb = Bomb::new(1, 0, 0, 2, &[]);
        bomb.custom_slide = Some(crate::custom::BombSlideState::new(1, 0, Direction::Right));
        let mut bombs = vec![bomb];

        // Even under an extreme dt spike, step is clamped and stops before the wall at x=4
        for _ in 0..10 {
            crate::custom::step_sliding_bombs(5.0, &grid, &mut bombs, &[], &[]);
        }
        assert_eq!(bombs[0].x, 3);
        assert_eq!(bombs[0].y, 0);
        assert!(bombs[0].custom_slide.is_none());
    }

    #[test]
    fn contested_powerup_goes_to_closest_player_not_seat_zero() {
        let mut seats = demo_seats();
        seats.truncate(2);
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);

        let mut game = Game::new(MapId::Standard, &seats, false, false, Some(55));
        game.phase = GamePhase::Playing;
        game.powerups.clear();
        game.powerups.push(PowerUp::new(4, 0, PowerUpType::Bomb, None));
        // Seat 0 is barely within pickup radius (0.42 away), Seat 1 is right on top of it (0.05 away)
        game.players[0].x = 3.58;
        game.players[0].y = 0.0;
        game.players[1].x = 4.05;
        game.players[1].y = 0.0;

        let idle = PlayerInputState::default();
        game.step(1.0 / 60.0, idle, idle);

        assert!(game.powerups.is_empty());
        assert_eq!(game.players[0].max_bombs, 1, "farther Seat 0 must not steal pickup");
        assert_eq!(game.players[1].max_bombs, 2, "closer Seat 1 must win contested pickup");
    }

    #[test]
    fn preset_powerups_are_mirror_symmetric_across_maps() {
        for map in MapId::ALL {
            let presets = map.preset_powerups();
            for &(x, y, kind) in &presets {
                let mirror_x = (GRID_W as i32 - 1) - x;
                let mirror_y = (GRID_H as i32 - 1) - y;
                let has_pair = presets.iter().any(|&(px, py, pk)| {
                    pk == kind && ((px == mirror_x && py == y) || (px == x && py == mirror_y))
                });
                assert!(
                    has_pair,
                    "{map:?}: preset {kind:?} at ({x},{y}) must have a symmetric mirror twin"
                );
            }
        }
    }

    #[test]
    fn rating_progression_scales_by_difficulty_and_never_rewards_losses() {
        use crate::config::compute_rating_delta;

        let d_easy = compute_rating_delta(1000, true, 1, 1, Difficulty::Easy);
        let d_norm = compute_rating_delta(1000, true, 1, 1, Difficulty::Normal);
        let d_hard = compute_rating_delta(1000, true, 1, 1, Difficulty::Hard);
        let d_mast = compute_rating_delta(1000, true, 1, 1, Difficulty::Master);
        assert!(
            d_easy < d_norm && d_norm < d_hard && d_hard < d_mast,
            "win deltas should strictly scale by tier: {d_easy}, {d_norm}, {d_hard}, {d_mast}"
        );

        // Farming Easy bots at high rating has strong diminishing returns
        let d_farm = compute_rating_delta(2000, true, 0, 1, Difficulty::Easy);
        assert!(
            d_farm <= 10,
            "farming Easy bots at 2000 rating should yield minimal points (got {d_farm})"
        );

        // Losing never grants positive rating even with 4 KOs
        for diff in Difficulty::ALL {
            let d_loss = compute_rating_delta(1200, false, 4, 0, diff);
            assert!(
                d_loss < 0,
                "losing against {diff:?} must never increase rating (got {d_loss})"
            );
        }
    }

    #[test]
    fn screen_shake_starts_consistently_on_every_trigger() {
        let mut shake = ScreenShake::default();
        assert!(shake.offset().is_none());

        // Trigger for a starting range-2 bomb: must immediately produce a clean non-zero offset
        shake.trigger(0.14, 1.4 + 2.0 * 0.18);
        assert!(
            shake.offset().is_some(),
            "triggered screen shake must always produce a visible initial offset"
        );

        // Decays cleanly back to None once duration elapses
        for _ in 0..15 {
            shake.tick(1.0 / 60.0);
        }
        assert!(shake.offset().is_none());
    }

    #[test]
    fn stunned_player_takes_repeat_damage_and_resets_stun_on_second_explosion() {
        let mut seats = demo_seats();
        seats.truncate(2);
        seats[0].is_bot = false;
        seats[0].local_player_index = Some(0);
        seats[1].is_bot = false;
        seats[1].local_player_index = Some(1);

        let mut game = Game::new(MapId::Standard, &seats, false, false, Some(99));
        game.phase = GamePhase::Playing;
        game.grid.set(6, 5, Tile::Floor);
        game.players[0].x = 6.0;
        game.players[0].y = 5.0;
        game.players[0].lives = 3;

        let idle = PlayerInputState::default();

        // First explosion hits player 0 once across its burn window
        game.explosions.push(Explosion::new(
            1,
            6,
            5,
            game.players[1].id,
            10,
            vec![(6, 5), (5, 5), (7, 5)],
            vec![],
        ));
        for _ in 0..18 {
            game.step(1.0 / 60.0, idle, idle);
        }
        assert_eq!(
            game.players[0].lives, 2,
            "a single explosion must deal exactly 1 heart across its burn frames"
        );
        assert!(game.players[0].is_zapped(), "player should still be stunned after 0.30s");
        let decayed_stun = game.players[0].hurt_flash;
        assert!(
            decayed_stun < HURT_ZAP_DURATION - 0.25,
            "stun timer should have decayed before second blast (got {decayed_stun})"
        );

        // Second separate explosion hits while player is still stunned -> damages again & resets stun
        game.explosions.push(Explosion::new(
            2,
            6,
            5,
            game.players[1].id,
            20,
            vec![(6, 5)],
            vec![],
        ));
        game.step(1.0 / 60.0, idle, idle);
        assert_eq!(
            game.players[0].lives, 1,
            "a second explosion must damage a stunned player without post-hit immunity"
        );
        assert!(game.players[0].is_zapped());
        assert!(
            game.players[0].hurt_flash > HURT_ZAP_DURATION - 0.05,
            "second hit must reset stun timer back to full HURT_ZAP_DURATION (got {})",
            game.players[0].hurt_flash
        );

        // Third separate explosion finishes the stun-locked player
        game.explosions.push(Explosion::new(
            3,
            6,
            5,
            game.players[1].id,
            30,
            vec![(6, 5)],
            vec![],
        ));
        game.step(1.0 / 60.0, idle, idle);
        assert_eq!(game.players[0].lives, 0);
        assert!(!game.players[0].alive);
    }
}
